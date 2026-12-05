import assert from "node:assert/strict";
import { test } from "node:test";
import { appMenu, appSummary, dateText, filterApps, leftoverConfirm, leftoverResult, leftoverTotals, sizeText, sortApps, uninstallConfirm, DEFAULT_DIRECTION } from "../../src/scripts/uninstall-model.js";

const a = (name, extra = {}) => ({ id: name, name, version: null, publisher: null, install_date: null, size_bytes: null, install_location: null, can_uninstall: true, blocked: null, ...extra });

test("sorting puts unknown sizes and dates last when newest or largest first", () => {
  const list = [a("a", { size_bytes: 10, install_date: "2024-01-01" }), a("b"), a("c", { size_bytes: 50, install_date: "2025-01-01" })];
  assert.deepEqual(sortApps(list, "size", DEFAULT_DIRECTION.size).map((x) => x.name), ["c", "a", "b"]);
  assert.deepEqual(sortApps(list, "date", DEFAULT_DIRECTION.date).map((x) => x.name), ["c", "a", "b"]);
  assert.deepEqual(sortApps(list, "name", "desc").map((x) => x.name), ["c", "b", "a"]);
  assert.equal(list[0].name, "a");
});

test("filter matches name, publisher and version", () => {
  const list = [a("Alpha", { publisher: "Acme" }), a("Beta", { version: "2.0" })];
  assert.equal(filterApps(list, "acme").length, 1);
  assert.equal(filterApps(list, "2.0")[0].name, "Beta");
  assert.equal(filterApps(list, " ").length, 2);
  assert.equal(appSummary(1, 2), "1 of 2 programs.");
});

test("missing readings show a dash", () => {
  assert.equal(sizeText(a("x")), "-");
  assert.equal(dateText(a("x")), "-");
  assert.equal(sizeText(a("x", { size_bytes: 1048576 })), "1.0 MB");
});

test("wording says fluxCare deletes nothing itself and leftovers go to the Recycle Bin", () => {
  assert.match(uninstallConfirm(a("Foo")), /does not delete anything itself/);
  const totals = leftoverTotals(
    [{ path: "p1", size_bytes: 100, removable: true }, { path: "p2", size_bytes: 5, removable: false }, { path: "p3", size_bytes: 7, removable: true }],
    new Set(["p1", "p2"]),
  );
  assert.deepEqual(totals, { count: 1, bytes: 100 });
  assert.match(leftoverConfirm(totals), /1 folder .*Recycle Bin/);
  assert.match(leftoverResult({ removed_count: 2, removed_bytes: 0, failed: ["x"] }), /2 folders moved.*1 could not/);
});

test("menu disables uninstall for protected or busy programs", () => {
  const calls = [];
  const open = appMenu(a("A"), { busy: false, onUninstall: (x) => calls.push(x.name), onCopy: (t) => calls.push(t) });
  assert.equal(open[0].disabled, false);
  open[0].onSelect();
  open[1].onSelect();
  assert.deepEqual(calls, ["A", "A"]);
  assert.equal(appMenu(a("A", { can_uninstall: false }), { busy: false })[0].disabled, true);
  assert.equal(appMenu(a("A"), { busy: true })[0].disabled, true);
});
