import assert from "node:assert/strict";
import { test } from "node:test";
import { filterStartup, startupConfirm, startupCounts, startupNote, startupSummary } from "../../src/scripts/startup-model.js";

const e = (name, extra = {}) => ({ id: name, name, command: "C:/x/" + name + ".exe", publisher: null, file_exists: true, source: "Current user, Run key", all_users: false, enabled: true, ...extra });

test("filter by state and text", () => {
  const list = [e("Alpha", { publisher: "Acme" }), e("Beta", { enabled: false })];
  assert.equal(filterStartup(list, "", "on").length, 1);
  assert.equal(filterStartup(list, "", "off")[0].name, "Beta");
  assert.equal(filterStartup(list, "acme").length, 1);
  assert.equal(filterStartup(list, "  ").length, 2);
});

test("counts and summary", () => {
  const list = [e("a"), e("b", { enabled: false })];
  assert.deepEqual(startupCounts(list), { total: 2, on: 1 });
  assert.equal(startupSummary(2, startupCounts(list)), "2 shown. 1 of 2 start with Windows.");
});

test("wording says nothing is removed", () => {
  assert.match(startupConfirm(e("A"), false), /not removed/);
  assert.match(startupConfirm(e("A"), true), /start with Windows again/);
  assert.match(startupNote(e("A", { file_exists: false })), /left over/);
  assert.match(startupNote(e("A", { all_users: true })), /administrator/);
  assert.equal(startupNote(e("A")), "");
});

import { TABS, changeText, menuItems, restorable } from "../../src/scripts/startup-model.js";

test("tabs are startup apps, scheduled tasks and context menu (Services has its own page)", () => {
  assert.deepEqual(TABS.map((t) => t.label), ["Startup apps", "Scheduled tasks", "Context menu"]);
  assert.ok(TABS.every((t) => !t.link));
});

test("menu items follow the entry state and busy flag", () => {
  const calls = [];
  const items = menuItems(e("A", { enabled: false }), { busy: true, onToggle: (x) => calls.push(x.name), onCopy: (t) => calls.push(t) });
  assert.equal(items[0].label, "Turn on");
  assert.equal(items[0].disabled, true);
  items[1].onSelect();
  assert.deepEqual(calls, [e("A").command]);
});

test("only the newest change per entry can be restored, and only if it still differs", () => {
  const list = [e("A", { id: "a", enabled: false }), e("B", { id: "b", enabled: true })];
  const changes = [
    { id: "a", name: "A", enabled: false, was_enabled: true, at_unix: 9 },
    { id: "a", name: "A", enabled: true, was_enabled: false, at_unix: 5 },
    { id: "b", name: "B", enabled: true, was_enabled: true, at_unix: 4 },
    { id: "gone", name: "G", enabled: false, was_enabled: true, at_unix: 3 },
  ];
  const got = restorable(changes, list);
  assert.deepEqual(got.map((x) => x.entry.id), ["a"]);
  assert.equal(changeText(changes[0]), "A turned off");
});

import { EXTRA_TABS, extraConfirm, filterExtra, restorableExtra } from "../../src/scripts/startup-model.js";

test("extra tabs are no longer marked soon", () => {
  assert.ok(TABS.every((t) => !t.soon));
});

test("extra tab filter matches name, company and where", () => {
  const list = [
    { name: "Updater", publisher: "Contoso", command: "a.exe", when: "At sign-in", enabled: true },
    { name: "Share", publisher: null, command: "b.dll", scope: "Files", enabled: false },
  ];
  assert.equal(filterExtra(list, "contoso").length, 1);
  assert.equal(filterExtra(list, "files").length, 1);
  assert.equal(filterExtra(list, "", "off").length, 1);
});

test("extra tab wording says nothing is removed", () => {
  assert.match(extraConfirm("tasks", { name: "X" }, false), /stays in Task Scheduler/);
  assert.match(extraConfirm("context", { name: "X" }, false), /not uninstalled/);
  assert.equal(EXTRA_TABS.tasks.idPrefix, "task|");
});

test("undo list uses the tab's own log entries only", () => {
  const list = [{ id: "Mine", name: "Mine", enabled: false }];
  const changes = [
    { id: "task|Mine", name: "Mine", enabled: false, was_enabled: true, at_unix: 2 },
    { id: "menu|Files|Mine", name: "Mine", enabled: false, was_enabled: true, at_unix: 1 },
  ];
  assert.equal(restorableExtra(changes, list, "task|").length, 1);
  assert.equal(restorableExtra(changes, list, "menu|").length, 0);
});
