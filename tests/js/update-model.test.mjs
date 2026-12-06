import assert from "node:assert/strict";
import { test } from "node:test";
import { filterUpdates, sourceLabel, updateCountText, updateOutcome } from "../../src/scripts/update-model.js";

const items = [
  { name: "Zed", id: "Zed.Zed", version: "1", available: "2", source: "winget" },
  { name: "7-Zip", id: "7zip.7zip", version: "1", available: "2", source: "winget" },
];

test("the list is sorted by name and filtered by name or id", () => {
  assert.deepEqual(filterUpdates(items, "").map((u) => u.name), ["7-Zip", "Zed"]);
  assert.deepEqual(filterUpdates(items, "7ZIP").map((u) => u.name), ["7-Zip"]);
  assert.deepEqual(filterUpdates(items, "nothing"), []);
});

test("count wording", () => {
  assert.match(updateCountText(0), /up to date/);
  assert.equal(updateCountText(1), "1 app has a newer version.");
  assert.equal(updateCountText(27), "27 apps have a newer version.");
});

test("outcomes", () => {
  assert.equal(updateOutcome({ verdict: "ok" }, "A").tone, "success");
  assert.equal(updateOutcome({ verdict: "cancelled" }, "A").tone, "info");
  assert.equal(updateOutcome({ verdict: "failed" }, "A").tone, "error");
});

test("source labels", () => {
  assert.equal(sourceLabel("msstore"), "Microsoft Store");
  assert.equal(sourceLabel(""), "unknown");
});

test("drivers are grouped by class and filtered", async () => {
  const { groupDrivers, driverCountText } = await import("../../src/scripts/update-model.js");
  const drivers = [
    { name: "B card", class: "Net", provider: "Intel", version: "1", date: null },
    { name: "A card", class: "Display", provider: "NVIDIA", version: "2", date: "2026-01-01" },
    { name: "C card", class: "Net", provider: "Realtek", version: "3", date: null },
  ];
  assert.deepEqual(groupDrivers(drivers, "").map((g) => [g.className, g.items.length]), [["Display", 1], ["Net", 2]]);
  assert.deepEqual(groupDrivers(drivers, "realtek").map((g) => g.items[0].name), ["C card"]);
  assert.equal(driverCountText(1), "1 driver installed.");
  assert.equal(driverCountText(177), "177 drivers installed.");
});
