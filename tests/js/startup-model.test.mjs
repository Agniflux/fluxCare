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
