import assert from "node:assert/strict";
import { test } from "node:test";
import { HISTORY, latest, linePoints, percentText, pushSample, rateText, scaleMax, topBy } from "../../src/scripts/monitor-model.js";

test("history keeps the newest readings and never mutates", () => {
  const before = [1, 2];
  const after = pushSample(before, 3, 2);
  assert.deepEqual(after, [2, 3]);
  assert.deepEqual(before, [1, 2]);
  assert.equal(HISTORY, 30);
});

test("a missing reading is kept as a gap, not as zero", () => {
  assert.deepEqual(pushSample([], undefined), [null]);
  assert.deepEqual(pushSample([], NaN), [null]);
  assert.equal(latest([5, null, null]), 5);
  assert.equal(latest([null]), null);
});

test("scale never drops below the floor", () => {
  assert.equal(scaleMax([[1, 2], [null]], 100), 100);
  assert.equal(scaleMax([[500, null], [20]], 100), 500);
});

test("line points run left to right with the newest at the right edge and gaps split the line", () => {
  const runs = linePoints([0, 100], 100, 50, 100, 2);
  assert.deepEqual(runs, ["0.0,50.0 100.0,0.0"]);
  const gap = linePoints([10, null, 10], 100, 50, 100, 3);
  assert.equal(gap.length, 2);
  const short = linePoints([100], 100, 50, 100, 3);
  assert.equal(short[0], "100.0,0.0");
});

test("values above the scale are clamped, not drawn off the chart", () => {
  assert.deepEqual(linePoints([200], 10, 10, 100, 1), ["0.0,0.0"]);
});

test("wording shows a dash for unknown values", () => {
  assert.equal(rateText(null), "-");
  assert.equal(rateText(1024), "1.0 KB/s");
  assert.equal(percentText(null), "-");
  assert.equal(percentText(41.6), "42%");
});

test("top lists skip unknown and zero values and sort largest first", () => {
  const list = [
    { pid: 1, name: "a", cpu_percent: 0 },
    { pid: 2, name: "b", cpu_percent: 5 },
    { pid: 3, name: "c", cpu_percent: null },
    { pid: 4, name: "d", cpu_percent: 9 },
  ];
  assert.deepEqual(topBy(list, "cpu_percent", 5).map((p) => p.name), ["d", "b"]);
  assert.equal(topBy(list, "cpu_percent", 1).length, 1);
});
