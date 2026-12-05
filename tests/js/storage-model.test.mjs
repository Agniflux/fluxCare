import assert from "node:assert/strict";
import { test } from "node:test";
import {
  defaultDuplicateTicks,
  fileName,
  folderOf,
  removeConfirm,
  removeResult,
  selectionTotals,
  sharePercent,
  summaryText,
  wouldRemoveAll,
} from "../../src/scripts/storage-model.js";

const group = {
  size: 100,
  files: [
    { path: "C:\\b\\copy.bin", size: 100, modified: 200 },
    { path: "C:\\a\\orig.bin", size: 100, modified: 100 },
    { path: "C:\\c\\copy2.bin", size: 100, modified: null },
  ],
};

test("by default the oldest copy of each group is kept and the others are ticked", () => {
  const ticked = defaultDuplicateTicks([group]);
  assert.equal(ticked.size, 2);
  assert.ok(!ticked.has("C:\\a\\orig.bin"));
});

test("a group can never have every copy ticked", () => {
  const ticked = new Set(["C:\\a\\orig.bin", "C:\\b\\copy.bin"]);
  assert.equal(wouldRemoveAll(group, ticked, "C:\\c\\copy2.bin"), true);
  assert.equal(wouldRemoveAll(group, new Set(["C:\\a\\orig.bin"]), "C:\\c\\copy2.bin"), false);
});

test("selection totals add up only the ticked files", () => {
  const totals = selectionTotals(group.files, new Set(["C:\\b\\copy.bin", "C:\\c\\copy2.bin"]));
  assert.deepEqual(totals, { count: 2, bytes: 200 });
});

test("share is clamped and safe for an empty folder", () => {
  assert.equal(sharePercent(50, 100), 50);
  assert.equal(sharePercent(5, 0), 0);
  assert.equal(sharePercent(500, 100), 100);
});

test("path helpers", () => {
  assert.equal(fileName("C:\\a\\b.txt"), "b.txt");
  assert.equal(folderOf("C:\\a\\b.txt"), "C:\\a");
  assert.equal(folderOf("b.txt"), "");
});

test("wording says what was left out and that the Recycle Bin can restore", () => {
  assert.match(summaryText({ total_bytes: 1024, total_files: 2, unreadable: 3, cancelled: true }, "sizes"), /3 folders could not be read.*stopped early/);
  assert.match(removeConfirm({ count: 1, bytes: 1024 }), /Recycle Bin.*restore/);
  assert.match(removeResult({ moved: 2, bytes: 2048, failed: [{ reason: "changed" }] }), /2 files moved.*1 could not be moved: changed/);
});
