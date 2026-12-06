//! Start-up size of the main window. The frontend's CSS is mobile first, so it
//! still works in a small window, but fluxCare should always open in its
//! desktop layout: at its default size when the screen has room for it, and
//! maximized when it does not (a small or highly scaled screen).

use tauri::{Manager, Runtime};

/// Default inner size from `tauri.conf.json`, in logical pixels.
pub const DESKTOP_WIDTH: f64 = 1100.0;
pub const DESKTOP_HEIGHT: f64 = 720.0;

/// Room for the window frame and title bar around the inner size, in logical pixels.
const FRAME_WIDTH: f64 = 16.0;
const FRAME_HEIGHT: f64 = 40.0;

/// True when a work area of this logical size cannot show the whole default window.
pub fn should_maximize(work_width: f64, work_height: f64) -> bool {
    work_width < DESKTOP_WIDTH + FRAME_WIDTH || work_height < DESKTOP_HEIGHT + FRAME_HEIGHT
}

/// Maximizes the main window if its screen is too small for the default size.
/// Best effort: if Windows does not report the screen, the window keeps its size.
pub fn fit_main_window<R: Runtime, M: Manager<R>>(manager: &M) {
    let Some(window) = manager.get_webview_window("main") else {
        return;
    };
    let Ok(Some(monitor)) = window.current_monitor() else {
        return;
    };
    let scale = monitor.scale_factor();
    if scale <= 0.0 {
        return;
    }
    let area = monitor.work_area().size;
    let (width, height) = (
        f64::from(area.width) / scale,
        f64::from(area.height) / scale,
    );
    if should_maximize(width, height) {
        log::info!("screen work area {width:.0}x{height:.0} is smaller than the default window; opening maximized");
        if let Err(error) = window.maximize() {
            log::warn!("could not maximize the window: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::should_maximize;

    #[test]
    fn full_hd_and_larger_keep_the_default_size() {
        assert!(!should_maximize(1920.0, 1040.0));
        assert!(!should_maximize(2560.0, 1400.0));
    }

    #[test]
    fn small_or_scaled_screens_open_maximized() {
        // 1366 x 768 at 150 %: about 911 x 485 logical pixels.
        assert!(should_maximize(911.0, 485.0));
        // 1280 x 720 laptop at 100 % with the taskbar.
        assert!(should_maximize(1280.0, 680.0));
        // Exactly the window plus its frame fits.
        assert!(!should_maximize(1116.0, 760.0));
        assert!(should_maximize(1115.0, 760.0));
    }
}
