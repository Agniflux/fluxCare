// Pure logic for the Storage page: choices, selection rules and wording.

import { formatBytes } from "./format.js";

export const TABS = [
  { id: "sizes", label: "Folder sizes" },
  { id: "large", label: "Large files" },
  { id: "duplicates", label: "Duplicates" },
];

export const LARGE_SIZES = [
  { value: 50, label: "50 MB or more" },
  { value: 100, label: "100 MB or more" },
  { value: 500, label: "500 MB or more" },
  { value: 1000, label: "1 GB or more" },
];

export const DUPLICATE_SIZES = [
  { value: 100, label: "100 KB or more" },
  { value: 1024, label: "1 MB or more" },
  { value: 10240, label: "10 MB or more" },
  { value: 102400, label: "100 MB or more" },
];

export function dateText(unixSeconds) {
  return unixSeconds == null ? "-" : new Date(unixSeconds * 1000).toLocaleDateString();
}

/** Share of the folder, 0 to 100, for the bar next to each size. */
export function sharePercent(size, total) {
  if (!total || total <= 0) return 0;
  return Math.min(100, Math.max(0, (size / total) * 100));
}

export function fileName(path) {
  return path.split(/[\\/]/).pop() || path;
}

/** The folder part of a path, for showing under the file name. */
export function folderOf(path) {
  const cut = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return cut > 0 ? path.slice(0, cut) : "";
}

/**
 * Starting selection for duplicates: every copy except the first of each
 * group, so one copy always stays. The first is the oldest by date, then by path.
 */
export function defaultDuplicateTicks(groups) {
  const ticked = new Set();
  for (const group of groups) {
    const keep = [...group.files].sort((a, b) => (a.modified ?? Infinity) - (b.modified ?? Infinity) || a.path.localeCompare(b.path))[0];
    for (const file of group.files) if (file !== keep) ticked.add(file.path);
  }
  return ticked;
}

/** Whether ticking `path` would leave no copy unticked in its group. */
export function wouldRemoveAll(group, ticked, path) {
  return group.files.every((f) => f.path === path || ticked.has(f.path));
}

export function selectionTotals(files, ticked) {
  let count = 0;
  let bytes = 0;
  for (const f of files) {
    if (ticked.has(f.path)) {
      count += 1;
      bytes += f.size;
    }
  }
  return { count, bytes };
}

export function summaryText(report, kind) {
  const partial = report.cancelled ? " The scan was stopped early, so this is not complete." : "";
  const unreadable = report.unreadable > 0 ? ` ${report.unreadable} folder${report.unreadable === 1 ? "" : "s"} could not be read.` : "";
  if (kind === "sizes") {
    return `${formatBytes(report.total_bytes)} in ${report.total_files} files.${unreadable}${partial}`;
  }
  if (kind === "large") {
    return `${report.files.length} largest files, from ${report.scanned_files} files looked at.${unreadable}${partial}`;
  }
  return `${report.groups.length} group${report.groups.length === 1 ? "" : "s"} of identical files. Removing the extra copies would free ${formatBytes(report.wasted_bytes)}.${unreadable}${partial}`;
}

export function removeConfirm(totals) {
  return `Move ${totals.count} file${totals.count === 1 ? "" : "s"} (${formatBytes(totals.bytes)}) to the Recycle Bin? You can restore them from there.`;
}

export function removeResult(report) {
  const done = `${report.moved} file${report.moved === 1 ? "" : "s"} moved to the Recycle Bin, ${formatBytes(report.bytes)}.`;
  return report.failed.length > 0 ? `${done} ${report.failed.length} could not be moved: ${report.failed[0].reason}` : done;
}
