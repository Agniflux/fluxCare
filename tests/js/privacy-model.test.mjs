import assert from "node:assert/strict";
import { test } from "node:test";
import { browserRules, closeFirstText, groupByTopic, openBrowsers, privacyConfirmMessage } from "../../src/scripts/privacy-model.js";

const r = (id, app, topic, extra = {}) => ({ id, app, topic, category: "Browsers", installed: true, running: false, ...extra });

test("only installed browser rules are listed", () => {
  const list = [r("a", "Chrome", "Cookies"), r("b", "Brave", "Cookies", { installed: false }), { id: "w", category: "Windows", installed: true }];
  assert.deepEqual(browserRules(list).map((x) => x.id), ["a"]);
});

test("groups follow the fixed topic order and sort browsers A to Z", () => {
  const list = [r("1", "Edge", "Browsing history"), r("2", "Firefox", "Cookies"), r("3", "Chrome", "Cookies"), r("4", "Chrome", "Temporary internet files"), r("5", "X", "Zeta")];
  const groups = groupByTopic(list);
  assert.deepEqual(groups.map((g) => g.topic), ["Temporary internet files", "Cookies", "Browsing history", "Zeta"]);
  assert.deepEqual(groups[1].rules.map((x) => x.app), ["Chrome", "Firefox"]);
});

test("open browsers are listed once and only when selected", () => {
  const list = [r("1", "Chrome", "Cookies", { running: true }), r("2", "Chrome", "Browsing history", { running: true }), r("3", "Edge", "Cookies", { running: true })];
  assert.deepEqual(openBrowsers(list, new Set(["1", "2"])), ["Chrome"]);
  assert.equal(closeFirstText([]), "");
  assert.match(closeFirstText(["Chrome", "Edge"]), /^Chrome and Edge are open/);
  assert.match(closeFirstText(["Chrome"]), /Chrome is open. Close it first/);
});

test("confirm text says whether a copy is kept", () => {
  assert.match(privacyConfirmMessage({ count: 3 }, "permanent", []), /cannot be restored/);
  assert.match(privacyConfirmMessage({ count: 1 }, "recycle", ["Chrome"]), /Recycle Bin.*Chrome is open/);
});

import { closeFirstTitle, topicCaution } from "../../src/scripts/privacy-model.js";

test("the open-browser notice names each browser once", () => {
  assert.equal(closeFirstTitle([]), "");
  assert.equal(closeFirstTitle(["Microsoft Edge"]), "Close Microsoft Edge to clean its data.");
  assert.equal(closeFirstTitle(["Google Chrome", "Microsoft Edge"]), "Close Google Chrome and Microsoft Edge to clean their data.");
});

test("cookies and history say they start unticked", () => {
  assert.match(topicCaution("Cookies"), /Unticked by default/);
  assert.match(topicCaution("Browsing history"), /Unticked by default/);
  assert.equal(topicCaution("Temporary internet files"), "");
});
