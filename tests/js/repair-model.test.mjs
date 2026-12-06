import assert from "node:assert/strict";
import { test } from "node:test";
import { CLEAR_WORD, DELETE_WORD, EVENT_LOGS, REPAIR_TOOLS, typedMatches, trimDrives, updateLines, verdictText, wipeAmount, wipeConfirmMatches } from "../../src/scripts/repair-model.js";

test("the wipe needs the exact typed word", () => {
  assert.equal(wipeConfirmMatches("WIPE"), true);
  assert.equal(wipeConfirmMatches("  WIPE "), true);
  assert.equal(wipeConfirmMatches("wipe"), false);
  assert.equal(wipeConfirmMatches(""), false);
  assert.equal(wipeConfirmMatches(null), false);
});

test("every tool has a label, a detail and a time estimate", () => {
  const ids = new Set();
  for (const t of REPAIR_TOOLS) {
    assert.ok(t.label && t.detail && t.minutes);
    assert.ok(!ids.has(t.id));
    ids.add(t.id);
  }
  assert.equal(REPAIR_TOOLS.find((t) => t.id === "dism_check").admin, false);
});

test("verdicts map to a tone and plain words", () => {
  assert.equal(verdictText("ok", "X").tone, "success");
  assert.equal(verdictText("problems", "X").tone, "warning");
  assert.equal(verdictText("cancelled", "X").tone, "neutral");
  assert.equal(verdictText("anything else", "X").tone, "error");
});

test("update lines show dates and never invent readings", () => {
  const lines = updateLines({ last_install: "2026-12-01 10:22:33", last_check: null, reboot_pending: true, service_state: null });
  assert.deepEqual(lines, [
    ["Last update installed", "2026-12-01"],
    ["Last check for updates", "Unknown"],
    ["Restart needed", "Yes"],
  ]);
});

test("only SSDs are offered for TRIM", () => {
  const drives = [{ letter: "C", ssd: true }, { letter: "D", ssd: false }, { letter: "E", ssd: null }];
  assert.deepEqual(trimDrives(drives).map((d) => d.letter), ["C"]);
});

test("the wipe leaves a reserve of at least 2 GB", () => {
  const gb = 1024 ** 3;
  assert.equal(wipeAmount({ total_bytes: 100 * gb, free_bytes: 50 * gb }), 48 * gb);
  assert.equal(wipeAmount({ total_bytes: 1000 * gb, free_bytes: 100 * gb }), Math.floor(100 * gb - 1000 * gb / 50));
  assert.equal(wipeAmount({ total_bytes: 100 * gb, free_bytes: gb }), 0);
});

test("typed words are exact and the Security log is not offered", () => {
  assert.equal(typedMatches("CLEAR", CLEAR_WORD), true);
  assert.equal(typedMatches("clear", CLEAR_WORD), false);
  assert.equal(typedMatches(" DELETE ", DELETE_WORD), true);
  assert.equal(typedMatches("DELETE", CLEAR_WORD), false);
  assert.ok(!EVENT_LOGS.some((l) => l.id === "Security"));
});
