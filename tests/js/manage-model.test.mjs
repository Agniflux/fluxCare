import assert from "node:assert/strict";
import { test } from "node:test";
import {
  DEFAULT_DIRECTION,
  canEndProcess,
  cpuText,
  endProcessMessage,
  filterProcesses,
  filterServices,
  memoryText,
  processKey,
  processTotals,
  serviceActions,
  serviceCounts,
  sortProcesses,
  startTypeLabel,
  startTypeMessage,
  stateLabel,
} from "../../src/scripts/manage-model.js";

const p = (pid, name, extra = {}) => ({ pid, name, user: null, path: null, memory_bytes: null, cpu_percent: null, start_key: String(pid), critical: false, ...extra });

test("sorting by memory puts the largest first and unknown last", () => {
  const list = [p(1, "a", { memory_bytes: 10 }), p(2, "b"), p(3, "c", { memory_bytes: 50 })];
  assert.deepEqual(sortProcesses(list, "memory", DEFAULT_DIRECTION.memory).map((x) => x.pid), [3, 1, 2]);
  assert.deepEqual(sortProcesses(list, "memory", "asc").map((x) => x.pid), [2, 1, 3]);
});

test("sorting by name ignores case and does not change the input", () => {
  const list = [p(1, "beta"), p(2, "Alpha")];
  assert.deepEqual(sortProcesses(list, "name", "asc").map((x) => x.name), ["Alpha", "beta"]);
  assert.equal(list[0].name, "beta");
});

test("filter matches name, pid, user and path", () => {
  const list = [p(10, "chrome.exe", { user: "PC\\bob", path: "C:\\x\\chrome.exe" }), p(20, "notepad.exe")];
  assert.equal(filterProcesses(list, "CHROME").length, 1);
  assert.equal(filterProcesses(list, "20")[0].name, "notepad.exe");
  assert.equal(filterProcesses(list, "bob").length, 1);
  assert.equal(filterProcesses(list, "  ").length, 2);
});

test("only unprotected, identifiable processes can be ended", () => {
  assert.equal(canEndProcess(p(1, "a")), true);
  assert.equal(canEndProcess(p(1, "a", { critical: true })), false);
  assert.equal(canEndProcess(p(1, "a", { start_key: null })), false);
  assert.equal(canEndProcess(null), false);
  assert.equal(processKey(p(7, "a")), "7:7");
  assert.match(endProcessMessage(p(7, "a.exe")), /Unsaved work/);
});

test("missing readings show a dash, never a made-up number", () => {
  assert.equal(cpuText(p(1, "a")), "-");
  assert.equal(cpuText(p(1, "a", { cpu_percent: 3.456 })), "3.5%");
  assert.equal(memoryText(p(1, "a")), "-");
  assert.deepEqual(processTotals([p(1, "a", { memory_bytes: 5 }), p(2, "b")]), { count: 2, memory: 5 });
});

const s = (name, extra = {}) => ({ name, display_name: name, description: null, account: null, state: "running", start_type: "automatic", can_stop: true, critical: false, ...extra });

test("service filter by state and text", () => {
  const list = [s("Spooler", { description: "Prints" }), s("Other", { state: "stopped" })];
  assert.equal(filterServices(list, "", "running").length, 1);
  assert.equal(filterServices(list, "", "stopped")[0].name, "Other");
  assert.equal(filterServices(list, "prints").length, 1);
  assert.deepEqual(serviceCounts(list), { total: 2, running: 1 });
});

test("critical services offer no stop, restart or change", () => {
  const a = serviceActions(s("RpcSs", { critical: true }));
  assert.deepEqual([a.start, a.stop, a.restart, a.change], [false, false, false, false]);
  assert.match(a.reason, /Windows needs/);
});

test("actions follow the service state", () => {
  assert.equal(serviceActions(s("a")).stop, true);
  assert.equal(serviceActions(s("a", { can_stop: false })).stop, false);
  assert.equal(serviceActions(s("a", { state: "stopped" })).start, true);
  assert.equal(serviceActions(s("a", { state: "stopped", start_type: "disabled" })).start, false);
  assert.equal(serviceActions(s("a", { start_type: "boot" })).change, false);
  assert.equal(serviceActions(null).start, false);
});

test("labels are plain words", () => {
  assert.equal(stateLabel("start_pending"), "Starting");
  assert.equal(stateLabel("nonsense"), "Unknown");
  assert.equal(startTypeLabel("automatic_delayed"), "Automatic (delayed)");
  assert.match(startTypeMessage(s("Spooler"), "disabled"), /from Automatic to Disabled/);
});

import { SERVICE_DEFAULT_DIRECTION, sortServices, stateIcon } from "../../src/scripts/manage-model.js";

const SVC = [
  { name: "b", display_name: "Print Spooler", state: "running", start_type: "automatic", pid: 3412 },
  { name: "a", display_name: "fax", state: "stopped", start_type: "manual", pid: 0 },
  { name: "c", display_name: "Windows Update", state: "start_pending", start_type: "disabled", pid: 900 },
];

test("services sort by name A to Z, ignoring case", () => {
  assert.deepEqual(sortServices(SVC, "name", "asc").map((s) => s.name), ["a", "b", "c"]);
  assert.deepEqual(sortServices(SVC, "name", "desc").map((s) => s.name), ["c", "b", "a"]);
});

test("services sort by status, start type and PID", () => {
  assert.deepEqual(sortServices(SVC, "status", "asc").map((s) => s.name), ["b", "c", "a"]);
  assert.deepEqual(sortServices(SVC, "start", "asc").map((s) => s.name), ["b", "c", "a"]);
  assert.deepEqual(sortServices(SVC, "pid", SERVICE_DEFAULT_DIRECTION.pid).map((s) => s.name), ["b", "c", "a"]);
});

test("sorting services does not change the original list", () => {
  const copy = [...SVC];
  sortServices(SVC, "pid", "asc");
  assert.deepEqual(SVC, copy);
});

test("every service state has an icon", () => {
  assert.equal(stateIcon("running").icon, "play");
  assert.equal(stateIcon("stopped").icon, "square");
  assert.ok(stateIcon("start_pending").icon);
  assert.ok(stateIcon("anything").icon);
});

import {
  affinityCpus,
  groupProcesses,
  priorityText,
  processMenu,
  requestProcessFocus,
  takeProcessFocus,
  diskText,
  statusText,
} from "../../src/scripts/manage-model.js";

test("processes are grouped into apps, background and Windows, empty groups left out", () => {
  const list = [
    { pid: 1, group: "windows" },
    { pid: 2, group: "app" },
    { pid: 3, group: "app" },
  ];
  const groups = groupProcesses(list);
  assert.deepEqual(groups.map((g) => [g.id, g.items.length]), [["app", 2], ["windows", 1]]);
});

test("affinity mask becomes a list of CPU numbers within the core count", () => {
  assert.deepEqual(affinityCpus("5", 8), [0, 2]);
  assert.deepEqual(affinityCpus("18446744073709551615", 4), [0, 1, 2, 3]);
  assert.deepEqual(affinityCpus(null, 4), []);
});

test("priority, status and disk wording", () => {
  assert.equal(priorityText({ priority: "below_normal" }), "Below normal");
  assert.equal(priorityText({ priority: "realtime" }), "Real-time");
  assert.equal(priorityText({}), "-");
  assert.equal(statusText({ status: "not_responding" }), "Not responding");
  assert.equal(diskText({ disk_bytes_per_sec: null }), "-");
});

test("protected processes cannot be ended or changed from the menu", () => {
  const noop = () => {};
  const handlers = { busy: false, onEnd: noop, onPriority: noop, onAffinity: noop, onLocation: noop, onCopyPath: noop, onCopyName: noop };
  const guarded = processMenu({ name: "csrss.exe", critical: true, start_key: "1", path: "C:/x", priority: "normal", affinity: "1" }, handlers);
  for (const label of ["End task", "Set priority", "Set CPU affinity"]) {
    assert.equal(guarded.find((i) => i.label === label).disabled, true, label);
  }
  assert.equal(guarded.find((i) => i.label === "Open file location").disabled, false);
  const open = processMenu({ name: "a.exe", critical: false, start_key: "1", path: "C:/a.exe", priority: "normal", affinity: "1" }, handlers);
  assert.ok(open.every((i) => !i.disabled));
});

test("the Services page can ask Processes to select one process, once", () => {
  requestProcessFocus(42);
  assert.equal(takeProcessFocus(), 42);
  assert.equal(takeProcessFocus(), null);
});
