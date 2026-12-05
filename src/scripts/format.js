// Pure formatting helpers (unit tested). Missing values are shown as
// "Not available" so a gap is never hidden behind a made-up number.

export const NOT_AVAILABLE = "Not available";

const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];

/** 1024-based size with one decimal, e.g. 1.3 GB. Bytes have no decimal. */
export function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes < 0) return NOT_AVAILABLE;
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${Math.round(value)} B` : `${value.toFixed(1)} ${UNITS[unit]}`;
}

/** Whole-number percent such as "42%", or a clear "no reading" for null. */
export function formatPercent(percent) {
  if (!Number.isFinite(percent)) return "No reading yet";
  return `${Math.round(Math.min(100, Math.max(0, percent)))}%`;
}

/** Keeps a percentage inside 0..100 for bar widths. */
export function clampPercent(percent) {
  if (!Number.isFinite(percent)) return 0;
  return Math.min(100, Math.max(0, percent));
}

/** "3 days 4 hours", "2 hours 5 minutes", "12 minutes". */
export function formatDuration(totalSeconds) {
  if (!Number.isFinite(totalSeconds) || totalSeconds < 0) return NOT_AVAILABLE;
  const minutes = Math.floor(totalSeconds / 60);
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const mins = minutes % 60;
  const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
  if (days > 0) return hours > 0 ? `${plural(days, "day")} ${plural(hours, "hour")}` : plural(days, "day");
  if (hours > 0) return mins > 0 ? `${plural(hours, "hour")} ${plural(mins, "minute")}` : plural(hours, "hour");
  return plural(mins, "minute");
}

/** Returns the text, or "Not available" for null, undefined and blank values. */
export function orNotAvailable(value) {
  if (value == null) return NOT_AVAILABLE;
  const text = String(value).trim();
  return text === "" ? NOT_AVAILABLE : text;
}

/** "26100.4349" style build text, or just the build when there is no revision. */
export function formatBuild(build, revision) {
  if (!Number.isInteger(build)) return NOT_AVAILABLE;
  return Number.isInteger(revision) ? `${build}.${revision}` : String(build);
}

const DISK_KINDS = {
  fixed: "Fixed disk",
  removable: "Removable drive",
  network: "Network drive",
  optical: "Optical drive",
  ram_disk: "RAM disk",
};

export function diskKindLabel(kind) {
  return DISK_KINDS[kind] ?? "Drive";
}

/** A disk is "low" below 10 percent free. Returns false for unusable input. */
export function isLowSpace(freeBytes, totalBytes) {
  if (!(totalBytes > 0) || !(freeBytes >= 0)) return false;
  return freeBytes / totalBytes < 0.1;
}
