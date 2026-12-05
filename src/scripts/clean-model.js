// Pure logic for the Clean page: grouping, selection and totals. No DOM, so it
// can be tested with node.

import { formatBytes } from "./format.js";

/** The Clean page shows one tab per category, in this order. */
export const CATEGORY_ORDER = ["System", "Applications", "Windows"];

const RISK_LABELS = { low: "Low risk", medium: "Medium risk", high: "High risk" };

/** Groups rules by category in the fixed order; unknown categories go last. */
export function groupByCategory(rules) {
  const groups = new Map();
  for (const rule of rules) {
    if (!groups.has(rule.category)) groups.set(rule.category, []);
    groups.get(rule.category).push(rule);
  }
  const known = CATEGORY_ORDER.filter((name) => groups.has(name));
  const extra = [...groups.keys()].filter((name) => !CATEGORY_ORDER.includes(name)).sort();
  return [...known, ...extra].map((category) => ({ category, rules: groups.get(category) }));
}

export function defaultSelection(rules) {
  return new Set(rules.filter((rule) => rule.default_on).map((rule) => rule.id));
}

/** "all", "some" or "none" for a group of rule ids. */
export function triState(ids, selected) {
  const count = ids.filter((id) => selected.has(id)).length;
  if (count === 0) return "none";
  return count === ids.length ? "all" : "some";
}

/** Selected count, total, and analyzed size for the rules of one tab. */
export function tabSummary(rules, selected, report) {
  const ids = rules.map((rule) => rule.id);
  let bytes = 0;
  for (const id of ids) {
    const result = resultFor(report, id);
    if (selected.has(id) && result?.status === "scanned") bytes += result.total_bytes;
  }
  return { selected: ids.filter((id) => selected.has(id)).length, total: ids.length, bytes };
}

export function riskLabel(risk) {
  return RISK_LABELS[risk] ?? "Unknown risk";
}

export function resultFor(report, ruleId) {
  return report?.rules.find((rule) => rule.id === ruleId) ?? null;
}

/** Totals for the selected rules that were analyzed. */
export function selectionTotals(report, selected) {
  let count = 0;
  let bytes = 0;
  let rules = 0;
  for (const result of report?.rules ?? []) {
    if (!selected.has(result.id) || result.status !== "scanned") continue;
    count += result.item_count;
    bytes += result.total_bytes;
    if (result.item_count > 0) rules += 1;
  }
  return { count, bytes, rules };
}

/** True if a selected rule has no complete result yet, so Analyze must run again. */
export function needsAnalysis(report, selected) {
  if (!report) return true;
  for (const id of selected) {
    const result = resultFor(report, id);
    if (!result || result.status === "cancelled") return true;
  }
  return false;
}

/** Ids of rules that can actually be cleaned: selected, analyzed, with items. */
export function cleanableIds(report, selected) {
  return (report?.rules ?? [])
    .filter((r) => selected.has(r.id) && r.status === "scanned" && r.item_count > 0)
    .map((r) => r.id);
}

/** Columns the results table can be sorted by. */
export const SORT_KEYS = ["name", "count", "size"];
export const DEFAULT_SORT = { key: "size", dir: "desc" };

function compareBy(sort, nameOf) {
  const sign = sort.dir === "asc" ? 1 : -1;
  return (a, b) => {
    if (sort.key === "name") return sign * nameOf(a).localeCompare(nameOf(b), "en");
    const field = sort.key === "count" ? "count" : "bytes";
    const diff = a[field] - b[field];
    // Ties fall back to name, A to Z, so the order is stable and predictable.
    return diff !== 0 ? sign * diff : nameOf(a).localeCompare(nameOf(b), "en");
  };
}

/** Next sort when a column header is chosen: same column flips, a new column starts in its natural order. */
export function nextSort(current, key) {
  if (!SORT_KEYS.includes(key)) return current;
  if (current.key === key) return { key, dir: current.dir === "asc" ? "desc" : "asc" };
  return { key, dir: key === "name" ? "asc" : "desc" };
}

/**
 * Rows for the results table: one group per category with the rules that were
 * analyzed. Group totals count only selected rules, so they match what Clean
 * would remove. Rules that were not analyzed are left out; groups with no
 * analyzed rules are left out.
 */
export function resultGroups(rules, report, selected, sort = DEFAULT_SORT) {
  if (!report) return [];
  const groups = [];
  for (const { category, rules: categoryRules } of groupByCategory(rules)) {
    const rows = [];
    for (const rule of categoryRules) {
      const result = resultFor(report, rule.id);
      if (!result) continue;
      const scanned = result.status === "scanned";
      rows.push({ rule, result, count: scanned ? result.item_count : 0, bytes: scanned ? result.total_bytes : 0 });
    }
    if (rows.length === 0) continue;
    const chosen = rows.filter((row) => selected.has(row.rule.id));
    groups.push({
      category,
      rows: rows.sort(compareBy(sort, (row) => row.rule.name)),
      count: chosen.reduce((sum, row) => sum + row.count, 0),
      bytes: chosen.reduce((sum, row) => sum + row.bytes, 0),
    });
  }
  return groups.sort(compareBy(sort, (group) => group.category));
}

/** "3 of 8 selected" for the whole rule list. */
export function selectedText(rules, selected) {
  const count = rules.filter((rule) => selected.has(rule.id)).length;
  return `${count} of ${rules.length} selected`;
}

export function countText(count) {
  return `${count.toLocaleString("en-US")} ${count === 1 ? "item" : "items"}`;
}

/** One line shown beside a rule after it was analyzed. */
export function resultText(result) {
  if (!result) return "Not analyzed";
  switch (result.status) {
    case "scanned":
      return result.item_count === 0
        ? "Nothing to clean"
        : `${countText(result.item_count)}, ${formatBytes(result.total_bytes)}${result.limit_reached ? " or more" : ""}`;
    case "not_present":
      return "Not on this PC";
    case "skipped":
      return "Skipped";
    case "cancelled":
      return "Not finished";
    default:
      return "Not analyzed";
  }
}

/** Notes about things the scan could not read or refused, never hidden. */
export function resultNotes(result) {
  const notes = [];
  if (!result) return notes;
  if (result.unreadable_count > 0) {
    notes.push(`${countText(result.unreadable_count)} could not be read (in use or no permission).`);
  }
  if (result.blocked_count > 0) {
    notes.push(`${countText(result.blocked_count)} left out because they are protected.`);
  }
  if (result.link_skipped_count > 0) {
    notes.push(`${countText(result.link_skipped_count)} are links and were not followed.`);
  }
  if (result.limit_reached) notes.push("The scan stopped at its safety limit, so there may be more.");
  for (const target of result.skipped_targets ?? []) {
    notes.push(`${target.path}: ${target.reason}`);
  }
  return notes;
}

export function confirmMessage(totals, mode) {
  const what = `${countText(totals.count)} (${formatBytes(totals.bytes)}) from ${totals.rules} ${totals.rules === 1 ? "rule" : "rules"}`;
  if (mode === "permanent") {
    return `Permanently delete ${what}? This cannot be undone and nothing goes to the Recycle Bin.`;
  }
  return `Move ${what} to the Recycle Bin? You can restore them from there until you empty it.`;
}

export function cleanSummary(report) {
  const parts = [`${countText(report.removed_count)} ${report.mode === "permanent" ? "deleted" : "moved to the Recycle Bin"} (${formatBytes(report.removed_bytes)})`];
  if (report.skipped_count > 0) parts.push(`${countText(report.skipped_count)} skipped because they changed`);
  if (report.failed_count > 0) parts.push(`${countText(report.failed_count)} could not be removed`);
  if (report.cancelled) parts.push("stopped early");
  return `${parts.join(". ")}.`;
}
