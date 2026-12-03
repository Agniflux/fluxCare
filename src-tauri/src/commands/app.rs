use crate::error::AppError;
use crate::models::AppInfo;

const MAX_SOURCE_LEN: usize = 64;
const MAX_MESSAGE_LEN: usize = 500;

/// Returns static information about the application. Reads nothing from the system.
#[tauri::command]
pub fn get_app_info() -> Result<AppInfo, AppError> {
    Ok(AppInfo::current())
}

/// Writes a frontend error to the local log file. Input is length-limited and
/// stripped of control characters so the log cannot be forged or flooded.
#[tauri::command]
pub fn report_frontend_error(source: String, message: String) -> Result<(), AppError> {
    let source = sanitize_log_field(&source, MAX_SOURCE_LEN);
    let message = sanitize_log_field(&message, MAX_MESSAGE_LEN);
    if message.is_empty() {
        return Err(AppError::InvalidInput("message must not be empty".into()));
    }
    log::error!("[frontend:{source}] {message}");
    Ok(())
}

/// Replaces control characters (including newlines) with spaces and truncates
/// to `max` characters.
pub fn sanitize_log_field(input: &str, max: usize) -> String {
    input
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_command_returns_product_name() {
        let info = get_app_info().unwrap();
        assert_eq!(info.name, "fluxCare");
    }

    #[test]
    fn sanitize_strips_control_characters() {
        assert_eq!(sanitize_log_field("a\nb\r\nc\td", 100), "a b  c d");
    }

    #[test]
    fn sanitize_truncates() {
        let long = "x".repeat(1000);
        assert_eq!(sanitize_log_field(&long, 10).len(), 10);
    }

    #[test]
    fn sanitize_handles_multibyte_without_panicking() {
        let s = "é".repeat(100);
        assert_eq!(sanitize_log_field(&s, 5).chars().count(), 5);
    }

    #[test]
    fn empty_message_is_rejected() {
        let err = report_frontend_error("app".into(), " \n ".into()).unwrap_err();
        assert_eq!(err.code(), "invalid_input");
    }

    #[test]
    fn valid_report_succeeds() {
        assert!(report_frontend_error("app".into(), "something failed".into()).is_ok());
    }
}
