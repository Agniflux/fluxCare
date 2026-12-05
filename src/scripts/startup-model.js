// Pure logic for the Startup page: filtering, counts, wording and the restore list.

export const TABS = [
  { id: "apps", label: "Startup apps" },
  { id: "tasks", label: "Scheduled tasks" },
  { id: "context", label: "Context menu" },
];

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

/** Entries on the list that can be turned on or off from the context menu. */
export function menuItems(entry, { busy, onToggle, onCopy }) {
  return [
    { label: entry.enabled ? "Turn off" : "Turn on", disabled: busy, onSelect: () => onToggle(entry) },
    { label: "Copy command", onSelect: () => onCopy(entry.command) },
  ];
}

/**
 * Changes that can still be undone: the entry is still on the list and is not
 * already in the state it had before the change. Only the newest change per
 * entry counts, so restoring never fights a later change.
 */
export function restorable(changes, list) {
  const seen = new Set();
  const out = [];
  for (const change of changes) {
    if (seen.has(change.id)) continue;
    seen.add(change.id);
    const entry = list.find((e) => e.id === change.id);
    if (entry && entry.enabled !== change.was_enabled) out.push({ change, entry });
  }
  return out;
}

export function changeText(change) {
  return `${change.name} turned ${change.enabled ? "on" : "off"}`;
}

/** What each extra tab lists and how its wording reads. */
export const EXTRA_TABS = {
  tasks: {
    idPrefix: "task|",
    caption: "Scheduled tasks that run when you sign in or when Windows starts. Windows' own tasks are not listed.",
    column: "Runs automatically",
    searchLabel: "Search scheduled tasks",
    emptyText: "No scheduled tasks start at sign-in or startup.",
    note: "Turning a task off keeps it in Task Scheduler; you can turn it back on here. Some tasks need administrator rights to change.",
  },
  context: {
    idPrefix: "menu|",
    caption: "Add-ons that put extra items in the right-click menu of files, folders and the folder background.",
    column: "Shows in menu",
    searchLabel: "Search context menu items",
    emptyText: "No context-menu add-ons were found.",
    note: "Turning an add-on off hides its items for your account only; nothing is uninstalled. Menu items that are not add-ons (such as Open with Code) are not listed yet. Changes show the next time you open Explorer.",
  },
};

export function extraConfirm(kind, entry, enable) {
  if (kind === "tasks") {
    return enable
      ? `Let the task ${entry.name} run automatically again?`
      : `Stop the task ${entry.name} from running automatically? It stays in Task Scheduler and you can turn it back on here.`;
  }
  return enable
    ? `Show ${entry.name} in the right-click menu again?`
    : `Hide ${entry.name} from the right-click menu? It is not uninstalled and you can turn it back on here.`;
}

export function filterExtra(list, query, filter = "all") {
  const q = query.trim().toLowerCase();
  return list.filter((e) => {
    if (filter === "on" && !e.enabled) return false;
    if (filter === "off" && e.enabled) return false;
    if (!q) return true;
    return [e.name, e.publisher ?? "", e.command, e.when ?? e.scope ?? ""].some((t) => t.toLowerCase().includes(q));
  });
}

/** Changes that can still be undone on one extra tab; log ids carry the tab's prefix. */
export function restorableExtra(changes, list, prefix) {
  return restorable(
    changes.filter((c) => c.id.startsWith(prefix)).map((c) => ({ ...c, id: c.id.slice(prefix.length) })),
    list,
  );
}
