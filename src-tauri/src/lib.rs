//! fluxCare backend. All filesystem and Windows operations live in Rust and are
//! exposed to the frontend only through narrowly scoped Tauri commands.

pub mod cleaner;
pub mod cli;
pub mod commands;
pub mod error;
pub mod manage;
pub mod models;
pub mod rules;
pub mod safety;
pub mod storage;
pub mod sys;
pub mod window;
pub mod wipe;

use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

/// Local-only logging: stdout (debug builds) and a rotating file in the app log
/// directory. Nothing is sent over the network.
fn log_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let mut targets = vec![Target::new(TargetKind::LogDir {
        file_name: Some("fluxcare".into()),
    })];
    if cfg!(debug_assertions) {
        targets.push(Target::new(TargetKind::Stdout));
    }
    tauri_plugin_log::Builder::new()
        .targets(targets)
        .level(log::LevelFilter::Info)
        .max_file_size(1_000_000)
        .rotation_strategy(RotationStrategy::KeepOne)
        .build()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(log_plugin())
        .manage(commands::system::CpuSampler::new())
        .manage(commands::rules::ScanState::new())
        .manage(commands::processes::ProcessSampler::new())
        .manage(commands::system::PerfState::new())
        .manage(commands::storage::StorageState::new())
        .manage(commands::repair::RepairState::new())
        .invoke_handler(tauri::generate_handler![
            commands::processes::list_processes,
            commands::processes::end_process,
            commands::processes::open_windows_tool,
            commands::processes::set_process_priority,
            commands::processes::set_process_affinity,
            commands::processes::open_process_location,
            commands::processes::restart_as_administrator,
            commands::services::list_services,
            commands::services::control_service,
            commands::services::set_service_start_type,
            commands::startup::list_startup_entries,
            commands::startup::set_startup_enabled,
            commands::startup::list_startup_changes,
            commands::startup::list_startup_tasks,
            commands::startup::set_startup_task_enabled,
            commands::startup::list_context_menu_items,
            commands::startup::set_context_menu_item_enabled,
            commands::apps::list_installed_apps,
            commands::apps::uninstall_app,
            commands::apps::find_leftovers,
            commands::apps::remove_leftovers,
            commands::drivers::list_drivers,
            commands::update::list_software_updates,
            commands::update::update_software,
            commands::registry::scan_registry,
            commands::registry::clean_registry,
            commands::registry::list_registry_backups,
            commands::registry::restore_registry_backup,
            commands::repair::clear_event_logs,
            commands::repair::list_saved_credentials,
            commands::repair::delete_saved_credentials,
            commands::repair::get_repair_overview,
            commands::repair::run_repair_tool,
            commands::repair::cancel_repair,
            commands::repair::wipe_free_space,
            commands::rules::list_rules,
            commands::rules::scan_rules,
            commands::rules::cancel_scan,
            commands::rules::clean_rules,
            commands::rules::get_clean_history,
            commands::app::get_app_info,
            commands::app::report_frontend_error,
            commands::system::get_system_snapshot,
            commands::system::get_live_usage,
            commands::system::get_performance,
            commands::storage::list_storage_targets,
            commands::storage::pick_storage_folder,
            commands::storage::storage_folder_sizes,
            commands::storage::storage_large_files,
            commands::storage::storage_duplicates,
            commands::storage::cancel_storage_scan,
            commands::storage::remove_storage_files,
        ])
        .setup(|app| {
            log::info!(
                "{} {} started",
                models::PRODUCT_NAME,
                env!("CARGO_PKG_VERSION")
            );
            window::fit_main_window(app);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running fluxCare");
}
