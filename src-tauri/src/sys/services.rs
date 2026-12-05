//! Windows services through the Service Control Manager.

use windows::core::BOOL;
use windows::core::{Error, PCWSTR, PWSTR};
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
    EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QueryServiceConfig2W, QueryServiceConfigW,
    QueryServiceStatus, StartServiceW, ENUM_SERVICE_STATUS_PROCESSW, ENUM_SERVICE_TYPE,
    QUERY_SERVICE_CONFIGW, SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT,
    SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACCEPT_STOP, SERVICE_CHANGE_CONFIG,
    SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONFIG_DESCRIPTION, SERVICE_CONTROL_STOP,
    SERVICE_DELAYED_AUTO_START_INFO, SERVICE_DESCRIPTIONW, SERVICE_ERROR, SERVICE_QUERY_CONFIG,
    SERVICE_QUERY_STATUS, SERVICE_START, SERVICE_START_TYPE, SERVICE_STATE_ALL, SERVICE_STATUS,
    SERVICE_STOP, SERVICE_WIN32,
};

use crate::manage::is_critical_service;
use crate::models::manage::{ServiceAction, ServiceInfo, ServiceState, StartType};

const NO_CHANGE: u32 = 0xFFFF_FFFF;
const ERROR_ACCESS_DENIED: u32 = 0x8007_0005;

struct Sc(SC_HANDLE);

impl Drop for Sc {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenSCManagerW / OpenServiceW.
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

fn friendly(error: &Error) -> String {
    if error.code().0 as u32 == ERROR_ACCESS_DENIED {
        "Windows needs administrator rights for this. Start fluxCare as administrator and try again."
            .to_string()
    } else {
        error.message()
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn pwstr_to_string(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: Windows returns NUL-terminated strings inside the buffer we own.
    let text = unsafe { p.to_string() }.ok()?;
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn state_of(code: u32) -> ServiceState {
    match code {
        1 => ServiceState::Stopped,
        2 => ServiceState::StartPending,
        3 => ServiceState::StopPending,
        4 => ServiceState::Running,
        5 => ServiceState::ContinuePending,
        6 => ServiceState::PausePending,
        7 => ServiceState::Paused,
        _ => ServiceState::Unknown,
    }
}

fn start_type_of(code: u32, delayed: bool) -> StartType {
    match code {
        0 => StartType::Boot,
        1 => StartType::System,
        2 if delayed => StartType::AutomaticDelayed,
        2 => StartType::Automatic,
        3 => StartType::Manual,
        4 => StartType::Disabled,
        _ => StartType::Unknown,
    }
}

fn open_manager(access: u32) -> Result<Sc, String> {
    // SAFETY: null machine and database names mean the local, active database.
    unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), access) }
        .map(Sc)
        .map_err(|e| friendly(&e))
}

fn open_service(manager: &Sc, name: &str, access: u32) -> Result<Sc, String> {
    let name = wide(name);
    // SAFETY: `name` is NUL-terminated and outlives the call.
    unsafe { OpenServiceW(manager.0, PCWSTR(name.as_ptr()), access) }
        .map(Sc)
        .map_err(|e| friendly(&e))
}

struct Config {
    start_type: StartType,
    account: Option<String>,
    binary_path: Option<String>,
    description: Option<String>,
}

fn read_config(service: &Sc) -> Option<Config> {
    // SAFETY: each buffer is at least as large as Windows asked for, and the
    // strings inside are only read while the buffer is alive.
    unsafe {
        let mut needed = 0u32;
        let _ = QueryServiceConfigW(service.0, None, 0, &mut needed);
        if needed == 0 {
            return None;
        }
        let mut buffer = vec![0u8; needed as usize];
        let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        QueryServiceConfigW(service.0, Some(config), needed, &mut needed).ok()?;
        let config = &*config;

        let mut delayed = false;
        let mut size = 0u32;
        let _ = QueryServiceConfig2W(
            service.0,
            SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
            None,
            &mut size,
        );
        if size > 0 {
            let mut buf = vec![0u8; size as usize];
            if QueryServiceConfig2W(
                service.0,
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                Some(&mut buf),
                &mut size,
            )
            .is_ok()
            {
                delayed = (*buf.as_ptr().cast::<SERVICE_DELAYED_AUTO_START_INFO>())
                    .fDelayedAutostart
                    .as_bool();
            }
        }

        let mut description = None;
        let mut size = 0u32;
        let _ = QueryServiceConfig2W(service.0, SERVICE_CONFIG_DESCRIPTION, None, &mut size);
        if size > 0 {
            let mut buf = vec![0u8; size as usize];
            if QueryServiceConfig2W(
                service.0,
                SERVICE_CONFIG_DESCRIPTION,
                Some(&mut buf),
                &mut size,
            )
            .is_ok()
            {
                description =
                    pwstr_to_string((*buf.as_ptr().cast::<SERVICE_DESCRIPTIONW>()).lpDescription);
            }
        }

        Some(Config {
            start_type: start_type_of(config.dwStartType.0, delayed),
            account: pwstr_to_string(config.lpServiceStartName),
            binary_path: pwstr_to_string(config.lpBinaryPathName),
            description,
        })
    }
}

/// All Win32 services with their state and settings.
pub fn list() -> Result<Vec<ServiceInfo>, String> {
    let manager = open_manager(SC_MANAGER_ENUMERATE_SERVICE | SC_MANAGER_CONNECT)?;
    let mut buffer: Vec<u8> = vec![0; 256 * 1024];
    let mut result = Vec::new();
    let mut resume = 0u32;
    loop {
        let (mut needed, mut returned) = (0u32, 0u32);
        // SAFETY: the buffer and counters are valid for the call.
        let outcome = unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(&mut buffer),
                &mut needed,
                &mut returned,
                Some(&mut resume),
                PCWSTR::null(),
            )
        };
        // ERROR_MORE_DATA means "call again to get the rest".
        let more = matches!(&outcome, Err(e) if e.code().0 as u32 == 0x8007_00EA);
        if let Err(e) = &outcome {
            if !more {
                return Err(friendly(e));
            }
        }
        let rows = buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>();
        for i in 0..returned as usize {
            // SAFETY: Windows wrote `returned` rows at the start of the buffer.
            let row = unsafe { &*rows.add(i) };
            let Some(name) = pwstr_to_string(row.lpServiceName) else {
                continue;
            };
            let status = &row.ServiceStatusProcess;
            let config = open_service(&manager, &name, SERVICE_QUERY_CONFIG)
                .ok()
                .and_then(|s| read_config(&s));
            result.push(ServiceInfo {
                critical: is_critical_service(&name),
                display_name: pwstr_to_string(row.lpDisplayName).unwrap_or_else(|| name.clone()),
                description: config.as_ref().and_then(|c| c.description.clone()),
                state: state_of(status.dwCurrentState.0),
                start_type: config.as_ref().map_or(StartType::Unknown, |c| c.start_type),
                pid: (status.dwProcessId != 0).then_some(status.dwProcessId),
                account: config.as_ref().and_then(|c| c.account.clone()),
                binary_path: config.as_ref().and_then(|c| c.binary_path.clone()),
                can_stop: status.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0,
                name,
            });
        }
        if !more {
            break;
        }
    }
    result.sort_by_key(|s| s.display_name.to_lowercase());
    Ok(result)
}

fn current_state(service: &Sc) -> Result<ServiceState, String> {
    let mut status = SERVICE_STATUS::default();
    // SAFETY: `status` is a valid out parameter.
    unsafe { QueryServiceStatus(service.0, &mut status) }.map_err(|e| friendly(&e))?;
    Ok(state_of(status.dwCurrentState.0))
}

fn stop(service: &Sc) -> Result<(), String> {
    let mut status = SERVICE_STATUS::default();
    // SAFETY: `status` is a valid out parameter.
    unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) }
        .map_err(|e| friendly(&e))
}

fn wait_for(service: &Sc, wanted: ServiceState) -> Result<(), String> {
    for _ in 0..60 {
        if current_state(service)? == wanted {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    Err("The service did not change state within 15 seconds.".into())
}

fn start(service: &Sc) -> Result<(), String> {
    // SAFETY: no arguments are passed.
    unsafe { StartServiceW(service.0, None) }.map_err(|e| friendly(&e))
}

/// Starts, stops or restarts one service. Name checks and the critical-service
/// block are done by the caller.
pub fn control(name: &str, action: ServiceAction) -> Result<(), String> {
    let manager = open_manager(SC_MANAGER_CONNECT)?;
    let service = open_service(
        &manager,
        name,
        SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS,
    )?;
    match action {
        ServiceAction::Start => start(&service),
        ServiceAction::Stop => {
            stop(&service)?;
            wait_for(&service, ServiceState::Stopped)
        }
        ServiceAction::Restart => {
            if current_state(&service)? != ServiceState::Stopped {
                stop(&service)?;
                wait_for(&service, ServiceState::Stopped)?;
            }
            start(&service)
        }
    }
}

/// Changes the start type and returns the previous one. Boot and system
/// start types belong to drivers and are not offered.
pub fn set_start_type(name: &str, new: StartType) -> Result<StartType, String> {
    let (code, delayed) = match new {
        StartType::Automatic => (2u32, false),
        StartType::AutomaticDelayed => (2, true),
        StartType::Manual => (3, false),
        StartType::Disabled => (4, false),
        _ => return Err("That start type cannot be set here.".into()),
    };
    let manager = open_manager(SC_MANAGER_CONNECT)?;
    let service = open_service(&manager, name, SERVICE_QUERY_CONFIG | SERVICE_CHANGE_CONFIG)?;
    let old = read_config(&service).map_or(StartType::Unknown, |c| c.start_type);
    // SAFETY: only the start type is changed; every other argument is "no change".
    unsafe {
        ChangeServiceConfigW(
            service.0,
            ENUM_SERVICE_TYPE(NO_CHANGE),
            SERVICE_START_TYPE(code),
            SERVICE_ERROR(NO_CHANGE),
            PCWSTR::null(),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        )
    }
    .map_err(|e| friendly(&e))?;
    let mut info = SERVICE_DELAYED_AUTO_START_INFO {
        fDelayedAutostart: BOOL::from(delayed),
    };
    // SAFETY: `info` is a valid SERVICE_DELAYED_AUTO_START_INFO for the call.
    unsafe {
        ChangeServiceConfig2W(
            service.0,
            SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
            Some((&mut info as *mut SERVICE_DELAYED_AUTO_START_INFO).cast()),
        )
    }
    .map_err(|e| friendly(&e))?;
    Ok(old)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_well_known_services() {
        let services = list().unwrap();
        assert!(services.len() > 50, "only {}", services.len());
        let rpc = services
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case("RpcSs"))
            .expect("RpcSs");
        assert_eq!(rpc.state, ServiceState::Running);
        assert!(rpc.critical);
        assert!(rpc.pid.is_some());
        assert!(services.iter().any(|s| s.description.is_some()));
        assert!(services.iter().any(|s| s.start_type == StartType::Manual));
    }

    #[test]
    fn start_types_are_decoded() {
        assert_eq!(start_type_of(2, false), StartType::Automatic);
        assert_eq!(start_type_of(2, true), StartType::AutomaticDelayed);
        assert_eq!(start_type_of(4, false), StartType::Disabled);
        assert_eq!(start_type_of(9, false), StartType::Unknown);
        assert_eq!(state_of(4), ServiceState::Running);
    }

    #[test]
    fn driver_start_types_cannot_be_set() {
        assert!(set_start_type("Spooler", StartType::Boot).is_err());
        assert!(set_start_type("Spooler", StartType::Unknown).is_err());
    }
}
