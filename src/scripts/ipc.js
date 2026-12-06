// The only place the frontend talks to Rust. Every call goes through a named,
// permission-checked Tauri command. There is no generic "run this" channel.

/** Normalizes anything thrown by invoke() into `{ code, message }`. */
export function normalizeError(error) {
  if (error && typeof error === "object" && typeof error.message === "string") {
    return {
      code: typeof error.code === "string" ? error.code : "unknown",
      message: error.message,
    };
  }
  if (typeof error === "string" && error.length > 0) {
    return { code: "unknown", message: error };
  }
  return { code: "unknown", message: "Something went wrong." };
}

function getInvoke(globalObject = globalThis) {
  return globalObject.__TAURI__?.core?.invoke ?? null;
}

/** Calls a Rust command. Rejects with a normalized `{ code, message }`. */
export async function call(command, args = {}, globalObject = globalThis) {
  const invoke = getInvoke(globalObject);
  if (!invoke) {
    throw { code: "unavailable", message: "fluxCare is not running inside its desktop shell." };
  }
  try {
    return await invoke(command, args);
  } catch (error) {
    throw normalizeError(error);
  }
}

export function getAppInfo() {
  return call("get_app_info");
}

/** Windows, CPU model, device, memory and drives. */
export function getSystemSnapshot() {
  return call("get_system_snapshot");
}

/** CPU percent (null until two samples exist) and memory, for live meters. */
export function getLiveUsage() {
  return call("get_live_usage");
}

/** The built-in cleaning rules (id, name, category, risk, folders). */
export function listRules() {
  return call("list_rules");
}

/** Dry run for the given rule ids. Only ids are sent, never paths. Changes nothing. */
export function scanRules(ruleIds) {
  return call("scan_rules", { ruleIds });
}

export function cancelScan() {
  return call("cancel_scan");
}

/**
 * Removes what the scan with `scanId` found for `ruleIds`. Only ids go to
 * Rust, never paths. `mode` is "recycle" or "permanent". Call it only after
 * the user confirmed.
 */
export function cleanRules(scanId, ruleIds, mode) {
  return call("clean_rules", { scanId, ruleIds, mode });
}

export function getCleanHistory(limit = 10) {
  return call("get_clean_history", { limit });
}

/** Places the Storage page can analyse: drives, user folders and the folder chosen last. */
export function listStorageTargets() {
  return call("list_storage_targets");
}

/** Opens Windows' folder picker. Resolves to the new location, or null if cancelled. */
export function pickStorageFolder() {
  return call("pick_storage_folder");
}

export function storageFolderSizes(target) {
  return call("storage_folder_sizes", { target });
}

export function storageLargeFiles(target, minMb) {
  return call("storage_large_files", { target, minMb });
}

export function storageDuplicates(target, minKb) {
  return call("storage_duplicates", { target, minKb });
}

export function cancelStorageScan() {
  return call("cancel_storage_scan");
}

/** Sends files from the last scan to the Recycle Bin. Only paths that scan found are accepted. */
export function removeStorageFiles(paths) {
  return call("remove_storage_files", { paths });
}

/** CPU, memory, disk and network readings for the Monitor page. Read-only. */
export function getPerformance() {
  return call("get_performance");
}

/** Running processes with memory and CPU. Read-only. */
export function listProcesses() {
  return call("list_processes");
}

/** Changes a process's priority ("idle", "below_normal", "normal", "above_normal", "high"). */
export function setProcessPriority(pid, startKey, name, priority) {
  return call("set_process_priority", { pid, startKey, name, priority });
}

/** Limits a process to the given logical CPUs (numbers starting at 0). */
export function setProcessAffinity(pid, startKey, name, cpus) {
  return call("set_process_affinity", { pid, startKey, name, cpus });
}

/** Shows the process's program file in Explorer. */
export function openProcessLocation(pid, startKey, name) {
  return call("open_process_location", { pid, startKey, name });
}

/** Starts fluxCare again with administrator rights (Windows asks first) and closes this copy. */
export function restartAsAdministrator() {
  return call("restart_as_administrator");
}

/** Opens a Windows tool: "services" or "event_viewer". */
export function openWindowsTool(tool) {
  return call("open_windows_tool", { tool });
}

/** Ends one process. `startKey` and `name` come from the list, so only the process the user saw can be ended. */
export function endProcess(pid, startKey, name) {
  return call("end_process", { pid, startKey, name });
}

export function listServices() {
  return call("list_services");
}

/** `action` is "start", "stop" or "restart". */
export function controlService(name, action) {
  return call("control_service", { name, action });
}

/** Resolves to the previous start type. */
export function setServiceStartType(name, startType) {
  return call("set_service_start_type", { name, startType });
}

export function listStartupEntries() {
  return call("list_startup_entries");
}

export function setStartupEnabled(id, enabled) {
  return call("set_startup_enabled", { id, enabled });
}

export function listStartupChanges(limit = 20) {
  return call("list_startup_changes", { limit });
}

/** Scheduled tasks that run at sign-in or startup (Windows' own tasks are not listed). */
export function listStartupTasks() {
  return call("list_startup_tasks");
}

export function setStartupTaskEnabled(id, enabled) {
  return call("set_startup_task_enabled", { id, enabled });
}

/** Context-menu add-ons for files, folders and the folder background. */
export function listContextMenuItems() {
  return call("list_context_menu_items");
}

export function setContextMenuItemEnabled(id, enabled) {
  return call("set_context_menu_item_enabled", { id, enabled });
}

export function listInstalledApps() {
  return call("list_installed_apps");
}

export function uninstallApp(id) {
  return call("uninstall_app", { id });
}

export function findLeftovers(name, installLocation) {
  return call("find_leftovers", { name, installLocation: installLocation ?? null });
}

export function removeLeftovers(name, installLocation, paths) {
  return call("remove_leftovers", { name, installLocation: installLocation ?? null, paths });
}

/** Apps with a newer version, from Windows' package manager (winget). Needs the network; nothing is installed. */
export function listSoftwareUpdates() {
  return call("list_software_updates");
}

/** Installed device drivers (name, class, maker, version, date). Read-only. */
export function listDrivers() {
  return call("list_drivers");
}

/** Updates one app from that list. */
export function updateSoftware(id) {
  return call("update_software", { id });
}

/** Registry entries that point at missing files, for the chosen checks. Read-only. */
export function scanRegistry(checks) {
  return call("scan_registry", { checks });
}

/** Removes chosen entries after a backup. `confirm` must be the typed word REGISTRY. */
export function cleanRegistry(ids, confirm) {
  return call("clean_registry", { ids, confirm });
}

export function listRegistryBackups() {
  return call("list_registry_backups");
}

/** Puts a backup set back. It only adds entries; nothing is removed. */
export function restoreRegistryBackup(id) {
  return call("restore_registry_backup", { id });
}

/** Clears chosen event logs (Application, System, Setup). `confirm` must be CLEAR. */
export function clearEventLogs(names, confirm) {
  return call("clear_event_logs", { names, confirm });
}

/** Saved Windows credentials: names only, never passwords. */
export function listSavedCredentials() {
  return call("list_saved_credentials");
}

/** Deletes chosen saved credentials. `confirm` must be DELETE. */
export function deleteSavedCredentials(ids, confirm) {
  return call("delete_saved_credentials", { ids, confirm });
}

/** Administrator state, Windows Update status and fixed drives. Read-only. */
export function getRepairOverview() {
  return call("get_repair_overview");
}

/** Runs one fixed Windows tool (see repair-model.js). `drive` is only used for TRIM. */
export function runRepairTool(tool, drive = null) {
  return call("run_repair_tool", { tool, drive });
}

export function cancelRepair() {
  return call("cancel_repair");
}

/** Overwrites free space with zeros. `confirm` must be the typed word WIPE. */
export function wipeFreeSpace(drive, confirm) {
  return call("wipe_free_space", { drive, confirm });
}

/** Listens for scan and clean progress. Resolves to a function that stops listening. */
export async function onProgress(handler, globalObject = globalThis) {
  const listen = globalObject.__TAURI__?.event?.listen;
  if (!listen) return () => {};
  try {
    return await listen("fluxcare-progress", (event) => handler(event.payload));
  } catch {
    return () => {};
  }
}

/** Best effort: sends an error to the local log file. Never throws. */
export async function reportFrontendError(source, message) {
  try {
    await call("report_frontend_error", { source: String(source), message: String(message) });
  } catch {
    // Logging must never cause another error.
  }
}
