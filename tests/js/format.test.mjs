import assert from "node:assert/strict";
import { test } from "node:test";
import {
  NOT_AVAILABLE,
  clampPercent,
  diskKindLabel,
  formatBuild,
  formatBytes,
  formatDuration,
  formatPercent,
  isLowSpace,
  orNotAvailable,
} from "../../src/scripts/format.js";

test("formatBytes uses 1024 units with one decimal", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(512), "512 B");
  assert.equal(formatBytes(1024), "1.0 KB");
  assert.equal(formatBytes(1.3 * 1024 ** 3), "1.3 GB");
  assert.equal(formatBytes(5 * 1024 ** 4), "5.0 TB");
});

test("formatBytes rejects junk instead of guessing", () => {
  for (const bad of [-1, NaN, Infinity, null, undefined, "5"]) {
    assert.equal(formatBytes(bad), NOT_AVAILABLE, String(bad));
  }
});

test("formatPercent rounds, clamps and handles no reading", () => {
  assert.equal(formatPercent(41.6), "42%");
  assert.equal(formatPercent(140), "100%");
  assert.equal(formatPercent(-3), "0%");
  assert.equal(formatPercent(null), "No reading yet");
  assert.equal(formatPercent(undefined), "No reading yet");
});

test("clampPercent keeps bar widths in range", () => {
  assert.equal(clampPercent(50), 50);
  assert.equal(clampPercent(150), 100);
  assert.equal(clampPercent(-5), 0);
  assert.equal(clampPercent(null), 0);
});

test("formatDuration reads naturally", () => {
  assert.equal(formatDuration(30), "0 minutes");
  assert.equal(formatDuration(60), "1 minute");
  assert.equal(formatDuration(3600), "1 hour");
  assert.equal(formatDuration(3600 + 5 * 60), "1 hour 5 minutes");
  assert.equal(formatDuration(2 * 86400), "2 days");
  assert.equal(formatDuration(3 * 86400 + 4 * 3600), "3 days 4 hours");
  assert.equal(formatDuration(-1), NOT_AVAILABLE);
  assert.equal(formatDuration(NaN), NOT_AVAILABLE);
});

test("orNotAvailable treats blank values as missing", () => {
  assert.equal(orNotAvailable("Lenovo"), "Lenovo");
  for (const blank of [null, undefined, "", "   "]) assert.equal(orNotAvailable(blank), NOT_AVAILABLE);
});

test("formatBuild joins build and revision", () => {
  assert.equal(formatBuild(26100, 4349), "26100.4349");
  assert.equal(formatBuild(26100, null), "26100");
  assert.equal(formatBuild(null, 1), NOT_AVAILABLE);
});

test("diskKindLabel and isLowSpace", () => {
  assert.equal(diskKindLabel("fixed"), "Fixed disk");
  assert.equal(diskKindLabel("ram_disk"), "RAM disk");
  assert.equal(diskKindLabel("weird"), "Drive");
  assert.equal(isLowSpace(5, 100), true);
  assert.equal(isLowSpace(10, 100), false);
  assert.equal(isLowSpace(0, 0), false);
  assert.equal(isLowSpace(-1, 100), false);
});
