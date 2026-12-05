import assert from "node:assert/strict";
import { test } from "node:test";
import {
  cleanSummary,
  cleanableIds,
  confirmMessage,
  defaultSelection,
  groupByCategory,
  needsAnalysis,
  nextSort,
  resultGroups,
  resultNotes,
  resultText,
  selectedText,
  selectionTotals,
  tabSummary,
  triState,
} from "../../src/scripts/clean-model.js";

const rules = [
  { id: "a", category: "Applications", default_on: false },
  { id: "b", category: "Windows", default_on: true },
  { id: "c", category: "Windows", default_on: true },
  { id: "d", category: "Zeta", default_on: false },
  { id: "e", category: "System", default_on: false },
];

const result = (id, status, items = 0, bytes = 0, extra = {}) => ({
  id,
  status,
  item_count: items,
  total_bytes: bytes,
  unreadable_count: 0,
  blocked_count: 0,
  link_skipped_count: 0,
  limit_reached: false,
  skipped_targets: [],
  ...extra,
});

test("categories come in the fixed order, unknown ones last", () => {
  assert.deepEqual(
    groupByCategory(rules).map((g) => g.category),
    ["System", "Applications", "Windows", "Zeta"],
  );
  assert.deepEqual(groupByCategory(rules)[2].rules.map((r) => r.id), ["b", "c"]);
});

test("default selection follows default_on", () => {
  assert.deepEqual([...defaultSelection(rules)].sort(), ["b", "c"]);
});

test("tri-state", () => {
  assert.equal(triState(["b", "c"], new Set()), "none");
  assert.equal(triState(["b", "c"], new Set(["b"])), "some");
  assert.equal(triState(["b", "c"], new Set(["b", "c", "x"])), "all");
});

test("totals count only selected, analyzed rules", () => {
  const report = { rules: [result("b", "scanned", 3, 100), result("c", "scanned", 2, 50), result("a", "not_present")] };
  assert.deepEqual(selectionTotals(report, new Set(["b", "a"])), { count: 3, bytes: 100, rules: 1 });
  assert.deepEqual(selectionTotals(null, new Set(["b"])), { count: 0, bytes: 0, rules: 0 });
});

test("cleanable ids exclude empty, missing and unselected rules", () => {
  const report = { rules: [result("b", "scanned", 3, 100), result("c", "scanned", 0), result("a", "skipped")] };
  assert.deepEqual(cleanableIds(report, new Set(["a", "b", "c"])), ["b"]);
});

test("a new or cancelled selection needs a new analysis", () => {
  const report = { rules: [result("b", "scanned", 1, 1)] };
  assert.equal(needsAnalysis(null, new Set(["b"])), true);
  assert.equal(needsAnalysis(report, new Set(["b"])), false);
  assert.equal(needsAnalysis(report, new Set(["b", "c"])), true);
  assert.equal(needsAnalysis({ rules: [result("b", "cancelled")] }, new Set(["b"])), true);
  // Un-ticking rules never needs a new analysis.
  assert.equal(needsAnalysis(report, new Set()), false);
});

test("result text is plain and never invents numbers", () => {
  assert.equal(resultText(null), "Not analyzed");
  assert.equal(resultText(result("b", "scanned", 0)), "Nothing to clean");
  assert.equal(resultText(result("b", "scanned", 1, 2048)), "1 item, 2.0 KB");
  assert.equal(resultText(result("b", "scanned", 1500, 0, { limit_reached: true })), "1,500 items, 0 B or more");
  assert.equal(resultText(result("b", "not_present")), "Not on this PC");
});

test("notes report unreadable, protected and link counts", () => {
  const notes = resultNotes(
    result("b", "scanned", 1, 1, {
      unreadable_count: 2,
      blocked_count: 1,
      link_skipped_count: 3,
      skipped_targets: [{ path: "%X%", reason: "unknown variable" }],
    }),
  );
  assert.equal(notes.length, 4);
  assert.ok(notes[0].startsWith("2 items could not be read"));
  assert.deepEqual(resultNotes(null), []);
});

test("confirmation wording differs for permanent deletion", () => {
  const totals = { count: 2, bytes: 2048, rules: 1 };
  assert.match(confirmMessage(totals, "recycle"), /Recycle Bin\? You can restore/);
  assert.match(confirmMessage(totals, "permanent"), /cannot be undone/);
});

test("summary mentions skipped and failed items", () => {
  const text = cleanSummary({ mode: "recycle", removed_count: 5, removed_bytes: 1024, skipped_count: 1, failed_count: 2, cancelled: false });
  assert.match(text, /5 items moved to the Recycle Bin \(1\.0 KB\)/);
  assert.match(text, /1 item skipped/);
  assert.match(text, /2 items could not be removed/);
});

test("tab summary counts selected rules and analyzed bytes", () => {
  const report = { rules: [result("b", "scanned", 3, 100), result("c", "scanned", 2, 50)] };
  const group = rules.filter((r) => r.category === "Windows");
  assert.deepEqual(tabSummary(group, new Set(["b"]), report), { selected: 1, total: 2, bytes: 100 });
  assert.deepEqual(tabSummary(group, new Set(), null), { selected: 0, total: 2, bytes: 0 });
});

const named = [
  { id: "t1", name: "Temp", category: "Windows", default_on: true },
  { id: "t2", name: "Logs", category: "Windows", default_on: true },
  { id: "t3", name: "Cache", category: "Applications", default_on: true },
  { id: "t4", name: "Dumps", category: "System", default_on: false },
];
const namedReport = {
  rules: [
    result("t1", "scanned", 10, 5000),
    result("t2", "scanned", 3, 9000),
    result("t3", "scanned", 50, 1000),
    result("t4", "not_present"),
  ],
};

test("result groups are sorted by size, largest first, by default", () => {
  const groups = resultGroups(named, namedReport, new Set(["t1", "t2", "t3"]));
  assert.deepEqual(groups.map((g) => g.category), ["Windows", "Applications", "System"]);
  assert.deepEqual(groups[0].rows.map((r) => r.rule.id), ["t2", "t1"]);
  assert.equal(groups[0].bytes, 14000);
  assert.equal(groups[0].count, 13);
});

test("result group totals count only selected rules", () => {
  const groups = resultGroups(named, namedReport, new Set(["t1"]));
  const windows = groups.find((g) => g.category === "Windows");
  assert.equal(windows.bytes, 5000);
  assert.equal(windows.rows.length, 2, "unselected analyzed rules still show, unticked");
});

test("result groups can sort by count and by name", () => {
  const all = new Set(["t1", "t2", "t3"]);
  const byCount = resultGroups(named, namedReport, all, { key: "count", dir: "desc" });
  assert.deepEqual(byCount.map((g) => g.category), ["Applications", "Windows", "System"]);
  const byName = resultGroups(named, namedReport, all, { key: "name", dir: "asc" });
  assert.deepEqual(byName.map((g) => g.category), ["Applications", "System", "Windows"]);
  assert.deepEqual(byName[2].rows.map((r) => r.rule.name), ["Logs", "Temp"]);
});

test("result groups leave out rules that were not analyzed and need a report", () => {
  assert.deepEqual(resultGroups(named, null, new Set()), []);
  const partial = resultGroups(named, { rules: [result("t3", "scanned", 1, 1)] }, new Set(["t3"]));
  assert.deepEqual(partial.map((g) => g.category), ["Applications"]);
});

test("next sort flips the same column and starts new columns in their natural order", () => {
  assert.deepEqual(nextSort({ key: "size", dir: "desc" }, "size"), { key: "size", dir: "asc" });
  assert.deepEqual(nextSort({ key: "size", dir: "desc" }, "name"), { key: "name", dir: "asc" });
  assert.deepEqual(nextSort({ key: "name", dir: "asc" }, "count"), { key: "count", dir: "desc" });
  assert.deepEqual(nextSort({ key: "size", dir: "desc" }, "nope"), { key: "size", dir: "desc" });
});

test("selected text counts the whole list", () => {
  assert.equal(selectedText(named, new Set(["t1", "t3"])), "2 of 4 selected");
});
