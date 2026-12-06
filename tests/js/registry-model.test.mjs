import assert from "node:assert/strict";
import { test } from "node:test";
import {
  REGISTRY_AREAS,
  REGISTRY_CHECKS,
  defaultRegistrySelection,
  groupChecks,
  groupItems,
  readyChecks,
  resultText,
  typedConfirmMatches,
} from "../../src/scripts/registry-model.js";

test("every registry check is off by default", () => {
  assert.equal(defaultRegistrySelection().size, 0);
});

test("registry checks have unique ids, a known area and a known risk", () => {
  const ids = REGISTRY_CHECKS.map((c) => c.id);
  assert.equal(new Set(ids).size, ids.length);
  for (const check of REGISTRY_CHECKS) {
    assert.ok(REGISTRY_AREAS.includes(check.area), check.id);
    assert.ok(["low", "medium", "high"].includes(check.risk), check.id);
    assert.ok(check.name && check.description, check.id);
  }
});

test("registry wording never promises speed", () => {
  for (const check of REGISTRY_CHECKS) {
    assert.doesNotMatch(`${check.name} ${check.description}`, /faster|speed|boost|performance/i, check.id);
  }
});

test("checks are grouped in area order and none are lost", () => {
  const groups = groupChecks();
  assert.deepEqual(groups.map((g) => g.area), REGISTRY_AREAS);
  assert.equal(groups.reduce((n, g) => n + g.checks.length, 0), REGISTRY_CHECKS.length);
});

test("typed confirmation needs the exact word", () => {
  assert.equal(typedConfirmMatches("REGISTRY"), true);
  assert.equal(typedConfirmMatches("  REGISTRY "), true);
  assert.equal(typedConfirmMatches("registry"), false);
  assert.equal(typedConfirmMatches(""), false);
  assert.equal(typedConfirmMatches(null), false);
});

test("four checks are ready and the rest are only listed", () => {
  assert.deepEqual(readyChecks().map((c) => c.id).sort(), ["reg.app-paths", "reg.fonts", "reg.mui-cache", "reg.startup-missing"]);
  assert.ok(REGISTRY_CHECKS.some((c) => !c.ready));
});

test("found entries are grouped by check", () => {
  const items = [{ check: "reg.fonts" }, { check: "reg.app-paths" }, { check: "reg.fonts" }];
  const groups = groupItems(items);
  assert.deepEqual(groups.map((g) => [g.check.id, g.items.length]), [["reg.app-paths", 1], ["reg.fonts", 2]]);
});

test("the result sentence names every outcome", () => {
  assert.equal(resultText({ removed: 0, failed: [], skipped_admin: 0, changed_since_scan: 0 }), "Nothing was changed.");
  assert.equal(resultText({ removed: 1, failed: [], skipped_admin: 2, changed_since_scan: 0 }), "1 entry removed, 2 need administrator rights.");
});
