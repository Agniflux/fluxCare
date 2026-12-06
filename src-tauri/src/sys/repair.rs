//! Windows' own repair tools (SFC, DISM, DNS flush, TRIM) run as child
//! processes with fixed arguments, plus the read-only checks around them.
//!
//! JavaScript never supplies a program or an argument. The tool is picked from
//! a fixed list by name; the only free input is a drive letter that is checked
//! against the drives that are actually there.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use windows::core::HSTRING;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceSeekPenaltyProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY,
};
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    SfcVerify,
    SfcScan,
    DismCheck,
    DismScan,
    DismRestore,
    FlushDns,
    Trim,
}

impl Tool {
    pub fn parse(name: &str) -> Option<Tool> {
        Some(match name {
            "sfc_verify" => Tool::SfcVerify,
            "sfc_scan" => Tool::SfcScan,
            "dism_check" => Tool::DismCheck,
            "dism_scan" => Tool::DismScan,
            "dism_restore" => Tool::DismRestore,
            "flush_dns" => Tool::FlushDns,
            "trim" => Tool::Trim,
            _ => return None,
        })
    }

    pub fn id(self) -> &'static str {
        match self {
            Tool::SfcVerify => "sfc_verify",
            Tool::SfcScan => "sfc_scan",
            Tool::DismCheck => "dism_check",
            Tool::DismScan => "dism_scan",
            Tool::DismRestore => "dism_restore",
            Tool::FlushDns => "flush_dns",
            Tool::Trim => "trim",
        }
    }

    /// Windows refuses these without administrator rights.
    pub fn needs_admin(self) -> bool {
        !matches!(self, Tool::DismCheck)
    }

    /// Program and fixed arguments. `drive` is only used by TRIM.
    pub fn command(self, drive: Option<char>) -> Result<(PathBuf, Vec<String>), String> {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let system32 = PathBuf::from(root).join("System32");
        let (file, args): (&str, Vec<String>) = match self {
            Tool::SfcVerify => ("sfc.exe", vec!["/verifyonly".into()]),
            Tool::SfcScan => ("sfc.exe", vec!["/scannow".into()]),
            Tool::DismCheck => (
                "dism.exe",
                vec![
                    "/Online".into(),
                    "/Cleanup-Image".into(),
                    "/CheckHealth".into(),
                ],
            ),
            Tool::DismScan => (
                "dism.exe",
                vec![
                    "/Online".into(),
                    "/Cleanup-Image".into(),
                    "/ScanHealth".into(),
                ],
            ),
            Tool::DismRestore => (
                "dism.exe",
                vec![
                    "/Online".into(),
                    "/Cleanup-Image".into(),
                    "/RestoreHealth".into(),
                ],
            ),
            Tool::FlushDns => ("ipconfig.exe", vec!["/flushdns".into()]),
            Tool::Trim => {
                let letter = drive
                    .filter(char::is_ascii_alphabetic)
                    .ok_or("Choose a drive.")?
                    .to_ascii_uppercase();
                ("defrag.exe", vec![format!("{letter}:"), "/L".into()])
            }
        };
        Ok((system32.join(file), args))
    }
}

/// Splits raw tool output into lines. SFC writes UTF-16; the others write the
/// console code page. A trailing odd byte of UTF-16 is kept for the next chunk.
#[derive(Default)]
pub struct LineSplitter {
    carry: Vec<u8>,
    wide: Option<bool>,
    partial: String,
}

impl LineSplitter {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.carry.extend_from_slice(chunk);
        if self.wide.is_none() && self.carry.len() >= 2 {
            self.wide = Some(
                self.carry
                    .iter()
                    .skip(1)
                    .step_by(2)
                    .take(8)
                    .any(|b| *b == 0),
            );
        }
        let Some(wide) = self.wide else {
            return Vec::new();
        };
        let text = if wide {
            let even = self.carry.len() / 2 * 2;
            let units: Vec<u16> = self.carry[..even]
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect();
            self.carry.drain(..even);
            String::from_utf16_lossy(&units)
        } else {
            let all = std::mem::take(&mut self.carry);
            String::from_utf8_lossy(&all).into_owned()
        };
        self.partial.push_str(&text.replace('\u{feff}', ""));
        let mut lines = Vec::new();
        while let Some(i) = self.partial.find(['\r', '\n']) {
            let line: String = self.partial.drain(..=i).collect();
            let line = line.trim();
            if !line.is_empty() {
                lines.push(line.to_string());
            }
        }
        lines
    }

    pub fn finish(&mut self) -> Option<String> {
        let rest = std::mem::take(&mut self.partial);
        let rest = rest.trim();
        (!rest.is_empty()).then(|| rest.to_string())
    }
}

/// The last percentage in a line such as `[==== 45.0% ====]` or `Verification 45% complete.`
pub fn percent_in(line: &str) -> Option<f32> {
    let end = line.rfind('%')?;
    let digits: String = line[..end]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let value: f32 = digits.replace(',', ".").parse().ok()?;
    (0.0..=100.0).contains(&value).then_some(value)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing wrong.
    Ok,
    /// Problems were found and repaired.
    Fixed,
    /// Problems remain.
    Problems,
    /// The tool could not do its job.
    Failed,
    Cancelled,
    /// Finished with exit code 0 but no phrase we know.
    Done,
}

impl Verdict {
    pub fn id(self) -> &'static str {
        match self {
            Verdict::Ok => "ok",
            Verdict::Fixed => "fixed",
            Verdict::Problems => "problems",
            Verdict::Failed => "failed",
            Verdict::Cancelled => "cancelled",
            Verdict::Done => "done",
        }
    }
}

/// Reads the tool's own words (English output) and the exit code.
pub fn judge(tool: Tool, lines: &[String], exit_code: Option<i32>, cancelled: bool) -> Verdict {
    if cancelled {
        return Verdict::Cancelled;
    }
    let text = lines.join("\n").to_lowercase();
    let has = |p: &str| text.contains(p);
    match tool {
        Tool::SfcVerify | Tool::SfcScan => {
            if has("did not find any integrity violations") {
                Verdict::Ok
            } else if has("successfully repaired") {
                Verdict::Fixed
            } else if has("unable to fix")
                || has("found integrity violations")
                || has("found corrupt")
            {
                Verdict::Problems
            } else if has("could not perform") || has("must be an administrator") {
                Verdict::Failed
            } else if exit_code == Some(0) {
                Verdict::Done
            } else {
                Verdict::Failed
            }
        }
        Tool::DismCheck | Tool::DismScan | Tool::DismRestore => {
            if exit_code != Some(0) {
                Verdict::Failed
            } else if has("is repairable") {
                Verdict::Problems
            } else if has("restore operation completed successfully") {
                Verdict::Fixed
            } else if has("no component store corruption detected")
                || has("operation completed successfully")
            {
                Verdict::Ok
            } else {
                Verdict::Done
            }
        }
        Tool::FlushDns | Tool::Trim => {
            if exit_code == Some(0) {
                Verdict::Done
            } else {
                Verdict::Failed
            }
        }
    }
}

#[derive(Debug)]
pub struct Outcome {
    pub exit_code: Option<i32>,
    pub cancelled: bool,
    pub lines: Vec<String>,
}

/// Runs the tool, calling `on_line` for each line of output. Stops it if
/// `cancel` becomes true. Keeps at most 5000 lines.
pub fn run(
    tool: Tool,
    drive: Option<char>,
    cancel: &AtomicBool,
    on_line: &mut dyn FnMut(&str),
) -> Result<Outcome, String> {
    let (program, args) = tool.command(drive)?;
    run_process(&program, &args, cancel, on_line)
}

pub(crate) fn run_process(
    program: &std::path::Path,
    args: &[String],
    cancel: &AtomicBool,
    on_line: &mut dyn FnMut(&str),
) -> Result<Outcome, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Windows could not start {}: {e}", program.display()))?;
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let mut readers = Vec::new();
    for pipe in [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        readers.push(std::thread::spawn(move || {
            let mut pipe = pipe;
            let mut buffer = [0u8; 4096];
            while let Ok(n) = pipe.read(&mut buffer) {
                if n == 0 || tx.send(buffer[..n].to_vec()).is_err() {
                    break;
                }
            }
        }));
    }
    drop(tx);

    let mut splitter = LineSplitter::default();
    let mut lines: Vec<String> = Vec::new();
    let mut cancelled = false;
    let mut take = |chunk: Vec<u8>, lines: &mut Vec<String>, on_line: &mut dyn FnMut(&str)| {
        for line in splitter.push(&chunk) {
            on_line(&line);
            if lines.len() < 5000 {
                lines.push(line);
            }
        }
    };
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(chunk) => take(chunk, &mut lines, on_line),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            let _ = child.kill();
            break;
        }
    }
    let status = child.wait().ok();
    for reader in readers {
        let _ = reader.join();
    }
    while let Ok(chunk) = rx.try_recv() {
        take(chunk, &mut lines, on_line);
    }
    if let Some(rest) = splitter.finish() {
        on_line(&rest);
        lines.push(rest);
    }
    Ok(Outcome {
        exit_code: status.and_then(|s| s.code()),
        cancelled,
        lines,
    })
}

// ---- SSD detection ----------------------------------------------------------

/// `Some(true)` for a drive without a seek penalty (an SSD), `Some(false)` for
/// a spinning disk, `None` if Windows does not say.
pub fn is_ssd(letter: char) -> Option<bool> {
    let path = HSTRING::from(format!(r"\\.\{}:", letter.to_ascii_uppercase()));
    // SAFETY: the handle is closed below; the query and result buffers are
    // valid locals of the sizes passed to DeviceIoControl.
    unsafe {
        let handle = CreateFileW(
            &path,
            0, // no data access, only the query
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .ok()?;
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        let mut out = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
        let mut returned = 0u32;
        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut out as *mut DEVICE_SEEK_PENALTY_DESCRIPTOR).cast()),
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut returned),
            None,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        ok.then_some(!out.IncursSeekPenalty)
    }
}

// ---- Windows Update status --------------------------------------------------

#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
pub struct UpdateStatus {
    /// "2026-12-01 10:22:33" in UTC, as Windows records it.
    pub last_install: Option<String>,
    pub last_check: Option<String>,
    pub reboot_pending: bool,
    /// State of the Windows Update service ("running", "stopped", ...), if readable.
    pub service_state: Option<String>,
}

fn key_exists(subkey: &str) -> bool {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    crate::sys::startup::open(HKEY_LOCAL_MACHINE, subkey, false).is_ok()
}

pub fn update_status() -> UpdateStatus {
    use crate::sys::registry::read_hklm_string;
    const BASE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update";
    let service_state = crate::sys::services::list().ok().and_then(|list| {
        list.into_iter()
            .find(|s| s.name.eq_ignore_ascii_case("wuauserv"))
            .map(|s| format!("{:?}", s.state).to_lowercase())
    });
    UpdateStatus {
        last_install: read_hklm_string(&format!(r"{BASE}\Results\Install"), "LastSuccessTime"),
        last_check: read_hklm_string(&format!(r"{BASE}\Results\Detect"), "LastSuccessTime"),
        reboot_pending: key_exists(&format!(r"{BASE}\RebootRequired"))
            || key_exists(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending",
            ),
        service_state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn tool_names_map_to_fixed_commands_only() {
        assert!(Tool::parse("sfc_scan; calc").is_none());
        assert!(Tool::parse("cmd").is_none());
        let (program, args) = Tool::SfcScan.command(None).unwrap();
        assert!(program.ends_with("sfc.exe"));
        assert_eq!(args, vec!["/scannow"]);
        assert!(Tool::Trim.command(None).is_err());
        assert!(Tool::Trim.command(Some('1')).is_err());
        let (_, args) = Tool::Trim.command(Some('d')).unwrap();
        assert_eq!(args, vec!["D:", "/L"]);
    }

    #[test]
    fn percent_is_read_from_sfc_and_dism_lines() {
        assert_eq!(percent_in("Verification 45% complete."), Some(45.0));
        assert_eq!(percent_in("[===========  62.3%            ]"), Some(62.3));
        assert_eq!(percent_in("no number here"), None);
        assert_eq!(percent_in("loaded 250%"), None);
    }

    #[test]
    fn utf16_and_plain_output_are_split_into_lines() {
        let mut s = LineSplitter::default();
        let mut bytes = vec![0xFF, 0xFE];
        for u in "Beginning scan.\r\nVerification 5% complete.\r\n".encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        // Split in the middle of a code unit.
        let mut got = s.push(&bytes[..11]);
        got.extend(s.push(&bytes[11..]));
        assert_eq!(got, vec!["Beginning scan.", "Verification 5% complete."]);

        let mut p = LineSplitter::default();
        let mut got = p.push(b"Deployment Image\r\n[=== 10.0% ===]\r[=== 20.0% ===]");
        got.extend(p.finish());
        assert_eq!(got.len(), 3);
    }

    #[test]
    fn verdicts_follow_the_tools_own_words_and_exit_code() {
        let v = |tool, text: &str, code, cancelled| judge(tool, &lines(text), code, cancelled);
        assert_eq!(
            v(
                Tool::SfcScan,
                "Windows Resource Protection did not find any integrity violations.",
                Some(0),
                false
            ),
            Verdict::Ok
        );
        assert_eq!(
            v(
                Tool::SfcScan,
                "Windows Resource Protection found corrupt files and successfully repaired them.",
                Some(0),
                false
            ),
            Verdict::Fixed
        );
        assert_eq!(
            v(
                Tool::SfcScan,
                "found corrupt files but was unable to fix some of them.",
                Some(0),
                false
            ),
            Verdict::Problems
        );
        assert_eq!(
            v(
                Tool::SfcScan,
                "Windows Resource Protection could not perform the requested operation.",
                Some(0),
                false
            ),
            Verdict::Failed
        );
        assert_eq!(
            v(
                Tool::DismScan,
                "No component store corruption detected.\nThe operation completed successfully.",
                Some(0),
                false
            ),
            Verdict::Ok
        );
        assert_eq!(
            v(
                Tool::DismScan,
                "The component store is repairable.",
                Some(0),
                false
            ),
            Verdict::Problems
        );
        assert_eq!(
            v(
                Tool::DismRestore,
                "The restore operation completed successfully.",
                Some(0),
                false
            ),
            Verdict::Fixed
        );
        assert_eq!(
            v(Tool::DismRestore, "Error: 740", Some(740), false),
            Verdict::Failed
        );
        assert_eq!(v(Tool::FlushDns, "", Some(0), false), Verdict::Done);
        assert_eq!(v(Tool::SfcScan, "", None, true), Verdict::Cancelled);
    }

    #[test]
    fn the_runner_streams_lines_and_reports_the_exit_code() {
        let mut seen = Vec::new();
        let out = run_process(
            std::path::Path::new("cmd.exe"),
            &["/C".into(), "echo one& echo two& exit 3".into()],
            &AtomicBool::new(false),
            &mut |l| seen.push(l.to_string()),
        )
        .unwrap();
        assert_eq!(out.exit_code, Some(3));
        assert_eq!(seen, vec!["one", "two"]);
        assert!(!out.cancelled);
    }

    #[test]
    fn the_runner_stops_a_tool_when_cancelled() {
        let cancel = AtomicBool::new(true);
        let out = run_process(
            std::path::Path::new("cmd.exe"),
            &["/C".into(), "ping -n 30 127.0.0.1 > nul".into()],
            &cancel,
            &mut |_| {},
        )
        .unwrap();
        assert!(out.cancelled);
    }

    #[test]
    fn update_status_reads_without_failing() {
        let _ = update_status();
    }

    #[test]
    fn ssd_check_does_not_panic_on_this_machine() {
        let _ = is_ssd('C');
        assert_eq!(is_ssd('9'), None);
    }
}
