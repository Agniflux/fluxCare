//! Read-only registry helpers. Only `HKEY_LOCAL_MACHINE` is used and every
//! caller passes a fixed, hard-coded sub key. Nothing here writes or deletes.

use windows::core::HSTRING;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
};

struct OpenKey(HKEY);

impl Drop for OpenKey {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by RegOpenKeyExW and is closed once.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn open_hklm(subkey: &str) -> Option<OpenKey> {
    let mut key = HKEY::default();
    // SAFETY: `key` is a valid out pointer and the sub key string outlives the call.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(subkey),
            None,
            KEY_READ | KEY_WOW64_64KEY,
            &mut key,
        )
    };
    status.is_ok().then_some(OpenKey(key))
}

fn query_raw(key: &OpenKey, value: &str) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
    let name = HSTRING::from(value);
    let mut kind = REG_VALUE_TYPE::default();
    let mut size: u32 = 0;
    // SAFETY: first call only asks for the required size.
    let status =
        unsafe { RegQueryValueExW(key.0, &name, None, Some(&mut kind), None, Some(&mut size)) };
    if status.is_err() || size == 0 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    // SAFETY: `buffer` is `size` bytes long, as reported by the first call.
    let status = unsafe {
        RegQueryValueExW(
            key.0,
            &name,
            None,
            Some(&mut kind),
            Some(buffer.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return None;
    }
    buffer.truncate(size as usize);
    Some((kind, buffer))
}

/// Reads a string value from `HKEY_LOCAL_MACHINE\<subkey>`. Returns `None` if
/// the key or value is missing or is not a string.
pub fn read_hklm_string(subkey: &str, value: &str) -> Option<String> {
    let key = open_hklm(subkey)?;
    let (kind, bytes) = query_raw(&key, value)?;
    if kind != REG_SZ && kind != REG_EXPAND_SZ {
        return None;
    }
    let wide: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let text = String::from_utf16_lossy(&wide);
    let text = text.trim_end_matches('\0').trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Reads a DWORD value from `HKEY_LOCAL_MACHINE\<subkey>`.
pub fn read_hklm_dword(subkey: &str, value: &str) -> Option<u32> {
    let key = open_hklm(subkey)?;
    let (kind, bytes) = query_raw(&key, value)?;
    if kind != REG_DWORD || bytes.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_known_string_value() {
        let name = read_hklm_string(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "ProductName",
        );
        assert!(name.is_some_and(|n| n.contains("Windows")));
    }

    #[test]
    fn missing_key_or_value_is_none() {
        assert_eq!(
            read_hklm_string(r"SOFTWARE\fluxCare\DoesNotExist", "x"),
            None
        );
        assert_eq!(
            read_hklm_string(
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "NoSuchValue"
            ),
            None
        );
    }

    #[test]
    fn wrong_type_is_none() {
        // CurrentBuildNumber is a string, not a DWORD.
        assert_eq!(
            read_hklm_dword(
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "CurrentBuildNumber"
            ),
            None
        );
    }
}
