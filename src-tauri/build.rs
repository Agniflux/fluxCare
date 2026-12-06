use tauri_build::{AppManifest, Attributes};

/// Every IPC command the frontend may call must be listed here.
/// Tauri then generates an `allow-<command>` permission for each one and
/// `capabilities/default.json` grants them explicitly. Nothing else is callable.
const COMMANDS: &[&str] = &[
    "get_app_info",
    "report_frontend_error",
    "get_system_snapshot",
    "get_live_usage",
    "get_performance",
    "list_storage_targets",
    "pick_storage_folder",
    "storage_folder_sizes",
    "storage_large_files",
    "storage_duplicates",
    "cancel_storage_scan",
    "remove_storage_files",
    "list_drivers",
    "list_software_updates",
    "update_software",
    "scan_registry",
    "clean_registry",
    "list_registry_backups",
    "restore_registry_backup",
    "clear_event_logs",
    "list_saved_credentials",
    "delete_saved_credentials",
    "get_repair_overview",
    "run_repair_tool",
    "cancel_repair",
    "wipe_free_space",
    "list_rules",
    "scan_rules",
    "cancel_scan",
    "clean_rules",
    "get_clean_history",
    "list_processes",
    "end_process",
    "open_windows_tool",
    "set_process_priority",
    "set_process_affinity",
    "open_process_location",
    "restart_as_administrator",
    "list_services",
    "control_service",
    "set_service_start_type",
    "list_startup_entries",
    "set_startup_enabled",
    "list_startup_changes",
    "list_startup_tasks",
    "set_startup_task_enabled",
    "list_context_menu_items",
    "set_context_menu_item_enabled",
    "list_installed_apps",
    "uninstall_app",
    "find_leftovers",
    "remove_leftovers",
];

fn main() {
    tauri_build::try_build(Attributes::new().app_manifest(AppManifest::new().commands(COMMANDS)))
        .expect("failed to run tauri-build");
}
