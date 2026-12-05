import { HISTORY, latest, linePoints, percentText, pushSample, rateText, scaleMax, topBy } from "../monitor-model.js";
import { createCard, createSparkline, el, infoCaption, pageHeader } from "../components.js";
import { formatBytes } from "../format.js";
import { getPerformance, listProcesses } from "../ipc.js";

// Monitor page: live readings with two minutes of history. Every number is a
// real reading; one Windows does not give shows as a dash.

const POLL_MS = 2000;
const PROCESS_POLL_MS = 6000;
const MAX_POLL_FAILURES = 3;
const W = 300;
const H = 64;

function chartCard({ title, lines, legend }) {
  const value = el("p", { class: "m-0 text-section text-heading" });
  const detail = el("p", { class: "m-0 text-caption text-body-subtle" });
  const chart = createSparkline({ label: `${title}, last two minutes`, width: W, height: H, lines });
  const card = createCard({
    title,
    children: [value, chart.element, detail, legend ? el("p", { class: "m-0 text-caption text-body-subtle", text: legend }) : null],
  });
  return { element: card, value, detail, chart };
}

function topList(title, rows, valueText) {
  return createCard({
    title,
    children:
      rows.length === 0
        ? el("p", { class: "m-0 text-body-subtle", text: "Nothing to show yet." })
        : el("ol", { class: "m-0 p-0 list-none flex flex-col gap-1" },
            rows.map((p) =>
              el("li", { class: "flex justify-between gap-3 text-heading" }, [
                el("span", { class: "truncate", text: p.name, title: p.path ?? "" }),
                el("span", { class: "shrink-0", text: valueText(p) }),
              ]))),
  });
}

export async function renderMonitor() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px]" }, [
    pageHeader("Monitor", "Live CPU, memory, disk and network use. The charts show the last two minutes."),
  ]);

  const history = { cpu: [], memory: [], diskRead: [], diskWrite: [], down: [], up: [] };

  const cpu = chartCard({ title: "CPU", lines: 1 });
  const memory = chartCard({ title: "Memory", lines: 1 });
  const disk = chartCard({ title: "Disk", lines: 2, legend: "Solid line: read. Gray line: write. Whole PC, all drives." });
  const network = chartCard({ title: "Network", lines: 2, legend: "Solid line: download. Gray line: upload. Physical adapters only." });
  const tops = el("div", { class: "grid gap-4 grid-cols-1 min-[820px]:grid-cols-2" });
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });

  function draw(card, series, text, detail, max) {
    card.value.textContent = text;
    card.detail.textContent = detail;
    card.chart.update(series.map((values) => linePoints(values, W, H, max)));
  }

  function render(reading) {
    history.cpu = pushSample(history.cpu, reading.cpu_percent);
    history.memory = pushSample(history.memory, reading.memory.used_percent);
    history.diskRead = pushSample(history.diskRead, reading.disk_read_bps);
    history.diskWrite = pushSample(history.diskWrite, reading.disk_write_bps);
    history.down = pushSample(history.down, reading.net_down_bps);
    history.up = pushSample(history.up, reading.net_up_bps);

    draw(cpu, [history.cpu], percentText(latest(history.cpu)), "Share of the whole processor in use.", 100);
    draw(
      memory,
      [history.memory],
      percentText(latest(history.memory)),
      `${formatBytes(reading.memory.used_bytes)} of ${formatBytes(reading.memory.total_bytes)} in use.`,
      100,
    );
    const diskMax = scaleMax([history.diskRead, history.diskWrite], 1_048_576);
    draw(disk, [history.diskRead, history.diskWrite], rateText(latest(history.diskRead)), `Read ${rateText(latest(history.diskRead))}, write ${rateText(latest(history.diskWrite))}. Chart top is ${rateText(diskMax)}.`, diskMax);
    const netMax = scaleMax([history.down, history.up], 102_400);
    draw(network, [history.down, history.up], rateText(latest(history.down)), `Download ${rateText(latest(history.down))}, upload ${rateText(latest(history.up))}. Chart top is ${rateText(netMax)}.`, netMax);
  }

  async function renderTops() {
    const { processes } = await listProcesses();
    tops.replaceChildren(
      topList("Most CPU", topBy(processes, "cpu_percent"), (p) => `${p.cpu_percent.toFixed(1)}%`),
      topList("Most memory", topBy(processes, "memory_bytes"), (p) => formatBytes(p.memory_bytes)),
    );
  }

  try {
    render(await getPerformance());
    await renderTops().catch(() => {});
  } catch (error) {
    root.append(createCard({ title: "Monitor", children: el("p", { text: error?.message ?? "The readings could not be taken." }) }));
    return root;
  }

  root.append(
    el("div", { class: "grid gap-4 grid-cols-1 min-[820px]:grid-cols-2" }, [cpu.element, memory.element, disk.element, network.element]),
    status,
    tops,
    infoCaption(`Readings update every ${POLL_MS / 1000} seconds. Disk and network come from Windows' own counters. GPU use is not shown yet. Up to ${HISTORY} readings are kept while this page is open.`),
  );

  let failures = 0;
  const timer = setInterval(async () => {
    if (!root.isConnected) {
      clearInterval(timer);
      clearInterval(topTimer);
      return;
    }
    try {
      render(await getPerformance());
      failures = 0;
    } catch {
      failures += 1;
      if (failures >= MAX_POLL_FAILURES) {
        clearInterval(timer);
        clearInterval(topTimer);
        status.textContent = "Live updates stopped. Open this page again to retry.";
      }
    }
  }, POLL_MS);
  const topTimer = setInterval(() => {
    if (root.isConnected) renderTops().catch(() => {});
  }, PROCESS_POLL_MS);

  return root;
}
