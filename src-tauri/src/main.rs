// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Read-only command-line actions such as `--scan` run without a window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = fluxcare_lib::cli::try_run(&args) {
        std::process::exit(code);
    }
    fluxcare_lib::run();
}
