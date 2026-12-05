// Pure logic for the Uninstall page: sorting, filtering and wording.

import { formatBytes } from "./format.js";

const SORTS = {
  name: (a, b) => a.name.localeCompare(b.name, "en", { sensitivity: "base" }),
  publisher: (a, b) => (a.publisher ?? "").localeCompare(b.publisher ?? "", "en", { sensitivity: "base" }),
  // Dates are YYYY-MM-DD, so text order is date order. Unknown dates sort as oldest.
  date: (a, b) => (a.install_date ?? "").localeCompare(b.install_date ?? ""),
  size: (a, b) => (a.size_bytes ?? -1) - (b.size_bytes ?? -1),
};

/** Text sorts A to Z first; newest and largest come first. */
export const DEFAULT_DIRECTION = { name: "asc", publisher: "asc", date: "desc", size: "desc" };

export function sortApps(list, key, direction) {
  const compare = SORTS[key] ?? SORTS.name;
  const sign = direction === "desc" ? -1 : 1;
  return [...list].sort((a, b) => sign * compare(a, b) || SORTS.name(a, b));
}

export function filterApps(list, query) {
  const q = query.trim().toLowerCase();
  if (!q) return list;
  return list.filter((a) => [a.name, a.publisher ?? "", a.version ?? ""].some((t) => t.toLowerCase().includes(q)));
}

export function sizeText(app) {
  return app.size_bytes == null ? "-" : formatBytes(app.size_bytes);
}

export function dateText(app) {
  return app.install_date ?? "-";
}

export function appSummary(shown, total) {
  return `${shown} of ${total} programs.`;
}

export function uninstallConfirm(app) {
  return `Open the uninstaller for ${app.name}? The program's own uninstaller runs and you follow its steps. fluxCare does not delete anything itself, and you can check for leftover folders afterwards.`;
}

export function leftoverTotals(items, selected) {
  const chosen = items.filter((l) => l.removable && selected.has(l.path));
  return { count: chosen.length, bytes: chosen.reduce((sum, l) => sum + l.size_bytes, 0) };
}

export function leftoverConfirm(totals) {
  return `Move ${totals.count} ${totals.count === 1 ? "folder" : "folders"} (${formatBytes(totals.bytes)}) to the Recycle Bin? You can restore them from there until you empty it.`;
}

export function leftoverResult(report) {
  const done = `${report.removed_count} ${report.removed_count === 1 ? "folder" : "folders"} moved to the Recycle Bin (${formatBytes(report.removed_bytes)}).`;
  return report.failed.length > 0 ? `${done} ${report.failed.length} could not be removed.` : done;
}

/** Context-menu entries for one program. */
export function appMenu(app, { busy, onUninstall, onCopy }) {
  return [
    { label: "Uninstall...", disabled: busy || !app.can_uninstall, onSelect: () => onUninstall(app) },
    { label: "Copy name", onSelect: () => onCopy(app.name) },
  ];
}
