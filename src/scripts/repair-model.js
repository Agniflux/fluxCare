// Pure helpers for the Repair page. No DOM and no IPC.

/** The tools Windows already has. `admin` tools need administrator rights. */
export const REPAIR_TOOLS = [
  {
    id: "sfc_verify",
    label: "Check system files",
    detail: "Looks for damaged Windows files and changes nothing (sfc /verifyonly).",
    admin: true,
    minutes: "5 to 15 minutes",
  },
  {
    id: "sfc_scan",
    label: "Repair system files",
    detail: "Checks Windows files and replaces damaged ones from Windows' own cache (sfc /scannow).",
    admin: true,
    minutes: "5 to 20 minutes",
  },
  {
    id: "dism_check",
    label: "Quick image check",
    detail: "Asks Windows whether its component store was marked as damaged. Fast, changes nothing.",
    admin: false,
    minutes: "under a minute",
  },
  {
    id: "dism_scan",
    label: "Deep image check",
    detail: "Scans the Windows component store for damage. Changes nothing.",
    admin: true,
    minutes: "5 to 15 minutes",
  },
  {
    id: "dism_restore",
    label: "Repair Windows image",
    detail: "Repairs the component store. It may download files from Windows Update.",
    admin: true,
    minutes: "10 to 30 minutes",
  },
  {
    id: "flush_dns",
    label: "Flush DNS cache",
    detail: "Clears the saved website addresses. Windows fills it again as you browse.",
    admin: true,
    minutes: "a few seconds",
  },
];

export const WIPE_CONFIRM_WORD = "WIPE";

export function wipeConfirmMatches(text) {
  return typeof text === "string" && text.trim() === WIPE_CONFIRM_WORD;
}

/** Plain-language result for a tool's verdict. */
export function verdictText(verdict, toolLabel) {
  switch (verdict) {
    case "ok":
      return { tone: "success", title: `${toolLabel}: no problems found`, message: "Windows reported nothing wrong." };
    case "fixed":
      return { tone: "success", title: `${toolLabel}: problems were repaired`, message: "Restart the PC to finish." };
    case "problems":
      return { tone: "warning", title: `${toolLabel}: problems remain`, message: "Windows could not repair everything. Open the log for details." };
    case "cancelled":
      return { tone: "neutral", title: `${toolLabel}: stopped`, message: "You stopped it. Nothing more was changed." };
    case "done":
      return { tone: "success", title: `${toolLabel}: done`, message: "" };
    default:
      return { tone: "error", title: `${toolLabel}: did not finish`, message: "Windows reported an error. Open the log for details." };
  }
}

/** Windows Update status as short lines. Missing readings are skipped, never invented. */
export function updateLines(update) {
  if (!update) return [];
  const lines = [];
  // Windows records "2026-12-01 10:22:33" in UTC; show the date only.
  const when = (text) => (typeof text === "string" && /^\d{4}-\d{2}-\d{2}/.test(text) ? text.slice(0, 10) : null);
  lines.push(["Last update installed", when(update.last_install) ?? "Unknown"]);
  lines.push(["Last check for updates", when(update.last_check) ?? "Unknown"]);
  lines.push(["Restart needed", update.reboot_pending ? "Yes" : "No"]);
  if (update.service_state) lines.push(["Update service", update.service_state]);
  return lines;
}

/** Drives the wipe and TRIM may be offered for. */
export function trimDrives(drives) {
  return drives.filter((d) => d.ssd === true);
}

export function driveName(d) {
  return d.label ? `${d.letter}: ${d.label}` : `${d.letter}:`;
}

/** What the wipe will write, in bytes (free space minus the reserve it leaves alone). */
export function wipeAmount(drive) {
  const reserve = Math.max(2 * 1024 ** 3, Math.floor(drive.total_bytes / 50));
  return Math.max(0, drive.free_bytes - reserve);
}

/** The event logs fluxCare can clear. The Security log is an audit trail and is left alone. */
export const EVENT_LOGS = [
  { id: "Application", label: "Application", detail: "Messages from programs." },
  { id: "System", label: "System", detail: "Messages from Windows and drivers." },
  { id: "Setup", label: "Setup", detail: "Messages from installs and updates." },
];

export const CLEAR_WORD = "CLEAR";
export const DELETE_WORD = "DELETE";

export function typedMatches(text, word) {
  return typeof text === "string" && text.trim() === word;
}
