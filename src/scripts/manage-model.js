// Pure logic for the Processes and Services pages: sorting, filtering and
// wording. No DOM, so it can be tested with node.

import { formatBytes } from "./format.js";

const PROCESS_SORTS = {
  name: (a, b) => a.name.localeCompare(b.name, "en", { sensitivity: "base" }),
  pid: (a, b) => a.pid - b.pid,
  cpu: (a, b) => (a.cpu_percent ?? -1) - (b.cpu_percent ?? -1),
  memory: (a, b) => (a.memory_bytes ?? -1) - (b.memory_bytes ?? -1),
  status: (a, b) => (a.status ?? "").localeCompare(b.status ?? ""),
  disk: (a, b) => (a.disk_bytes_per_sec ?? -1) - (b.disk_bytes_per_sec ?? -1),
  user: (a, b) => (a.user ?? "").localeCompare(b.user ?? "", "en", { sensitivity: "base" }),
};

/** Text sorts A to Z first; numbers sort largest first. */
export const DEFAULT_DIRECTION = { name: "asc", user: "asc", pid: "asc", status: "asc", cpu: "desc", memory: "desc", disk: "desc" };

export function sortProcesses(list, key, direction) {
  const compare = PROCESS_SORTS[key] ?? PROCESS_SORTS.name;
  const sign = direction === "desc" ? -1 : 1;
  return [...list].sort((a, b) => sign * compare(a, b) || a.pid - b.pid);
}

export function filterProcesses(list, query) {
  const q = query.trim().toLowerCase();
  if (!q) return list;
  return list.filter((p) =>
    [p.name, String(p.pid), p.user ?? "", p.path ?? ""].some((text) => text.toLowerCase().includes(q)),
  );
}

export function processKey(p) {
  return `${p.pid}:${p.start_key ?? ""}`;
}

export function canEndProcess(p) {
  return Boolean(p) && !p.critical && p.start_key != null;
}

export function cpuText(p) {
  return p.cpu_percent == null ? "-" : `${p.cpu_percent.toFixed(1)}%`;
}

export function memoryText(p) {
  return p.memory_bytes == null ? "-" : formatBytes(p.memory_bytes);
}

export function diskText(p) {
  return p.disk_bytes_per_sec == null ? "-" : `${formatBytes(p.disk_bytes_per_sec)}/s`;
}

export function statusText(p) {
  return p.status === "not_responding" ? "Not responding" : "Running";
}

export const GROUPS = [
  { id: "app", label: "Apps" },
  { id: "background", label: "Background processes" },
  { id: "windows", label: "Windows processes" },
];

/** Splits a list into the three groups, keeping the order inside each. Empty groups are left out. */
export function groupProcesses(list) {
  return GROUPS.map((g) => ({ ...g, items: list.filter((p) => p.group === g.id) })).filter((g) => g.items.length > 0);
}

export const PRIORITIES = [
  { id: "idle", label: "Low" },
  { id: "below_normal", label: "Below normal" },
  { id: "normal", label: "Normal" },
  { id: "above_normal", label: "Above normal" },
  { id: "high", label: "High" },
];

export function priorityText(p) {
  if (p.priority === "realtime") return "Real-time";
  return PRIORITIES.find((x) => x.id === p.priority)?.label ?? "-";
}

/** Logical CPU numbers set in the affinity mask (a decimal string), limited to `cores`. */
export function affinityCpus(mask, cores) {
  if (mask == null) return [];
  const value = BigInt(mask);
  const out = [];
  for (let i = 0; i < Math.min(cores, 64); i += 1) if ((value >> BigInt(i)) & 1n) out.push(i);
  return out;
}

export function canChangeProcess(p) {
  return Boolean(p) && !p.critical && p.start_key != null;
}

/** Menu entries for a process row. */
export function processMenu(p, { busy, onEnd, onPriority, onAffinity, onLocation, onCopyPath, onCopyName }) {
  const change = busy || !canChangeProcess(p);
  return [
    { label: "End task", danger: true, disabled: busy || !canEndProcess(p), onSelect: () => onEnd(p) },
    { label: "Set priority", disabled: change || p.priority == null, onSelect: () => onPriority(p) },
    { label: "Set CPU affinity", disabled: change || p.affinity == null, onSelect: () => onAffinity(p) },
    { label: "Open file location", disabled: !p.path, onSelect: () => onLocation(p) },
    { label: "Copy path", disabled: !p.path, onSelect: () => onCopyPath(p.path) },
    { label: "Copy name", onSelect: () => onCopyName(p.name) },
  ];
}

let focusPid = null;
/** The Services page asks the Processes page to select a process. */
export function requestProcessFocus(pid) {
  focusPid = pid;
}
export function takeProcessFocus() {
  const pid = focusPid;
  focusPid = null;
  return pid;
}

export function processTotals(list) {
  const memory = list.reduce((sum, p) => sum + (p.memory_bytes ?? 0), 0);
  return { count: list.length, memory };
}

export function endProcessMessage(p) {
  return `End ${p.name} (process ${p.pid})? Unsaved work in it will be lost. Windows may restart some programs on its own.`;
}

const STATE_LABELS = {
  stopped: "Stopped",
  start_pending: "Starting",
  stop_pending: "Stopping",
  running: "Running",
  continue_pending: "Resuming",
  pause_pending: "Pausing",
  paused: "Paused",
  unknown: "Unknown",
};

const START_LABELS = {
  boot: "Boot (driver)",
  system: "System (driver)",
  automatic: "Automatic",
  automatic_delayed: "Automatic (delayed)",
  manual: "Manual",
  disabled: "Disabled",
  unknown: "Unknown",
};

/** Start types a person may choose. Driver start types are never offered. */
export const SETTABLE_START_TYPES = ["automatic", "automatic_delayed", "manual", "disabled"];

export function stateLabel(state) {
  return STATE_LABELS[state] ?? STATE_LABELS.unknown;
}

export function startTypeLabel(startType) {
  return START_LABELS[startType] ?? START_LABELS.unknown;
}

export function filterServices(list, query, stateFilter = "all") {
  const q = query.trim().toLowerCase();
  return list.filter((s) => {
    if (stateFilter === "running" && s.state !== "running") return false;
    if (stateFilter === "stopped" && s.state !== "stopped") return false;
    if (!q) return true;
    return [s.name, s.display_name, s.description ?? "", s.account ?? ""].some((t) => t.toLowerCase().includes(q));
  });
}

/** Which buttons make sense for a service right now, and why not. */
export function serviceActions(s) {
  if (!s) return { start: false, stop: false, restart: false, change: false, reason: "" };
  const running = s.state === "running";
  const stopped = s.state === "stopped";
  const blocked = s.critical ? "Windows needs this service, so fluxCare will not stop or change it." : "";
  return {
    start: stopped && s.start_type !== "disabled",
    stop: running && s.can_stop && !s.critical,
    restart: running && s.can_stop && !s.critical,
    change: !s.critical && !["boot", "system", "unknown"].includes(s.start_type),
    reason: blocked,
  };
}

export function serviceActionMessage(s, action) {
  const name = s.display_name;
  if (action === "stop") return `Stop ${name}? Programs that use it may stop working until it is started again.`;
  if (action === "restart") return `Restart ${name}? Programs that use it may be interrupted for a moment.`;
  return `Start ${name}?`;
}

export function startTypeMessage(s, startType) {
  return `Change ${s.display_name} from ${startTypeLabel(s.start_type)} to ${startTypeLabel(startType)}? You can change it back at any time.`;
}

export function serviceCounts(list) {
  return {
    total: list.length,
    running: list.filter((s) => s.state === "running").length,
  };
}

const SERVICE_SORTS = {
  name: (a, b) => a.display_name.localeCompare(b.display_name, "en", { sensitivity: "base" }),
  status: (a, b) => stateLabel(a.state).localeCompare(stateLabel(b.state), "en"),
  start: (a, b) => startTypeLabel(a.start_type).localeCompare(startTypeLabel(b.start_type), "en"),
  pid: (a, b) => (a.pid || 0) - (b.pid || 0),
};

/** Default direction per service column: text A to Z, PID largest first. */
export const SERVICE_DEFAULT_DIRECTION = { name: "asc", status: "asc", start: "asc", pid: "desc" };

/** Sorts services; ties fall back to the display name so the order is stable. */
export function sortServices(list, key, direction) {
  const compare = SERVICE_SORTS[key] ?? SERVICE_SORTS.name;
  const sign = direction === "desc" ? -1 : 1;
  return [...list].sort((a, b) => sign * compare(a, b) || SERVICE_SORTS.name(a, b));
}

/** Icon and tone for a service state. The label is always shown next to it. */
export function stateIcon(state) {
  if (state === "running") return { icon: "play", tone: "success" };
  if (state === "stopped") return { icon: "square", tone: "neutral" };
  if (state === "paused") return { icon: "pause", tone: "warning" };
  return { icon: "loader", tone: "warning" };
}
