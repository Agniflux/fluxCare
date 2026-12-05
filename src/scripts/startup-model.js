// Pure logic for the Startup page: filtering, counts and wording.

export function filterStartup(list, query, filter = "all") {
  const q = query.trim().toLowerCase();
  return list.filter((e) => {
    if (filter === "on" && !e.enabled) return false;
    if (filter === "off" && e.enabled) return false;
    if (!q) return true;
    return [e.name, e.publisher ?? "", e.command, e.source].some((t) => t.toLowerCase().includes(q));
  });
}

export function startupCounts(list) {
  return { total: list.length, on: list.filter((e) => e.enabled).length };
}

export function startupSummary(shown, counts) {
  return `${shown} shown. ${counts.on} of ${counts.total} start with Windows.`;
}

export function startupConfirm(entry, enable) {
  if (enable) return `Let ${entry.name} start with Windows again?`;
  return `Stop ${entry.name} from starting with Windows? The program is not removed and you can turn it back on here at any time.`;
}

export function startupNote(entry) {
  if (entry.file_exists === false) return "The program file was not found. This entry may be left over from something you uninstalled.";
  if (entry.all_users) return "Applies to everyone who uses this PC. Changing it needs administrator rights.";
  return "";
}
