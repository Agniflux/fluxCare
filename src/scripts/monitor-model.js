// Pure logic for the Monitor page: history, chart scaling and wording.

import { formatBytes } from "./format.js";

/** How many readings each chart keeps. At one reading every 2 seconds this is the last 60 seconds. */
export const HISTORY = 30;

/** Appends a reading (a number or null) and keeps the newest `limit`. Returns a new array. */
export function pushSample(history, value, limit = HISTORY) {
  const next = [...history, Number.isFinite(value) ? value : null];
  return next.length > limit ? next.slice(next.length - limit) : next;
}

/** Largest value to plot: the biggest reading, but never below `floor`, so a quiet line stays flat. */
export function scaleMax(series, floor) {
  let max = floor;
  for (const values of series) for (const v of values) if (v != null && v > max) max = v;
  return max;
}

/**
 * Turns readings into SVG polyline point strings, one per run of known values
 * (a missing reading leaves a gap). Newest value is at the right edge.
 */
export function linePoints(values, width, height, max, limit = HISTORY) {
  const step = limit > 1 ? width / (limit - 1) : 0;
  const offset = limit - values.length;
  const runs = [];
  let run = [];
  values.forEach((v, i) => {
    if (v == null) {
      if (run.length > 0) runs.push(run);
      run = [];
      return;
    }
    const x = (offset + i) * step;
    const y = height - (Math.min(Math.max(v, 0), max) / max) * height;
    run.push(`${x.toFixed(1)},${y.toFixed(1)}`);
  });
  if (run.length > 0) runs.push(run);
  return runs.map((r) => r.join(" "));
}

export function rateText(bytesPerSecond) {
  return bytesPerSecond == null ? "-" : `${formatBytes(bytesPerSecond)}/s`;
}

export function percentText(percent) {
  return percent == null ? "-" : `${percent.toFixed(0)}%`;
}

export function latest(values) {
  for (let i = values.length - 1; i >= 0; i -= 1) if (values[i] != null) return values[i];
  return null;
}

/** The `count` processes using the most of `key` ("cpu_percent" or "memory_bytes"). */
export function topBy(list, key, count = 5) {
  return list
    .filter((p) => p[key] != null && p[key] > 0)
    .sort((a, b) => b[key] - a[key] || a.pid - b.pid)
    .slice(0, count);
}
