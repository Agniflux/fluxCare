import { DEFAULT_DIRECTION, memoryText, cpuText, sortProcesses } from "../manage-model.js";
import { HISTORY, latest, linePoints, percentText, pushSample, rateText, scaleMax } from "../monitor-model.js";
import { createCard, createSparkline, el, infoCaption, pageHeader, sortHeader } from "../components.js";
import { formatBytes } from "../format.js";
import { getPerformance, listProcesses } from "../ipc.js";

// Monitor page: three live charts and the apps using the most. Every number is a
// real reading; one Windows does not give shows as a dash. Nothing is recorded.

const POLL_MS = 2000;
const PROCESS_POLL_MS = 6000;
const MAX_POLL_FAILURES = 3;
const W = 300;
const H = 64;
const TOP_COUNT = 5;

const TOP_COLUMNS = [
  { key: "name", label: "Name", align: "left" },
  { key: "cpu", label: "CPU", align: "right", width: "w-28" },
  { key: "memory", label: "Memory", align: "right", width: "w-32" },
];

/** A chart card: title and current value on one line, the chart, then a caption or legend. */
function chartCard({ title, lines, tones }) {
  const heading = el("h2", { class: "text-section m-0", text: title });
  const value = el("span", { class: "text-section text-heading" });
  const caption = el("div", { class: "text-caption text-body-subtle" });
  const chart = createSparkline({ label: `${title}, last 60 seconds`, width: W, height: H, lines, tones });
  const element = el("section", { class: "flex flex-col gap-3 p-4 bg-tint border border-default rounded-md" }, [
    el("div", { class: "flex items-baseline justify-between gap-3" }, [heading, value]),
    chart.element,
    caption,
  ]);
  return { element, heading, value, caption, chart };
}

function legendItem(toneClass, text) {
  return el("span", { class: "inline-flex items-center gap-1.5" }, [
    el("span", { class: `inline-block w-3 h-0.5 rounded-full bg-current ${toneClass}`, "aria-hidden": "true" }),
    text,
  ]);
}

export async function renderMonitor() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px]" }, [
    pageHeader("Monitor", "Live readings, updated every 2 seconds. Nothing is recorded or sent."),
  ]);

  const history = { cpu: [], memory: [], diskRead: [], diskWrite: [] };
  let cores = 1;
  const topState = { list: [], sort: { key: "cpu", dir: "desc" } };

  const cpu = chartCard({ title: "Processor", lines: 1 });
  const memory = chartCard({ title: "Memory", lines: 1 });
  const disk = chartCard({ title: "Disk", lines: 2, tones: ["text-accent-orange", "text-accent-purple"] });
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const head = el("tr");
  const body = el("tbody");

  function draw(card, series, text, max) {
    card.value.textContent = text;
    card.chart.update(series.map((values) => linePoints(values, W, H, max)));
  }

  function render(reading) {
    history.cpu = pushSample(history.cpu, reading.cpu_percent);
    history.memory = pushSample(history.memory, reading.memory.used_percent);
    history.diskRead = pushSample(history.diskRead, reading.disk_read_bps);
    history.diskWrite = pushSample(history.diskWrite, reading.disk_write_bps);

    draw(cpu, [history.cpu], percentText(latest(history.cpu)), 100);
    cpu.caption.textContent = `Last 60 seconds · ${cores} logical processors`;
    draw(memory, [history.memory], percentText(latest(history.memory)), 100);
    memory.caption.textContent = `${formatBytes(reading.memory.used_bytes)} of ${formatBytes(reading.memory.total_bytes)} in use`;

    const diskMax = scaleMax([history.diskRead, history.diskWrite], 1_048_576);
    const total = [latest(history.diskRead), latest(history.diskWrite)].reduce((sum, v) => sum + (v ?? 0), 0);
    disk.heading.textContent = `Disk ${reading.disk_drive}`;
    draw(disk, [history.diskRead, history.diskWrite], latest(history.diskRead) == null && latest(history.diskWrite) == null ? "-" : rateText(total), diskMax);
    disk.caption.replaceChildren(
      el("div", { class: "flex flex-wrap items-center gap-x-4 gap-y-1" }, [
        legendItem("text-accent-orange", `Read ${rateText(latest(history.diskRead))}`),
        legendItem("text-accent-purple", `Write ${rateText(latest(history.diskWrite))}`),
      ]),
    );
  }

  function renderTable() {
    head.replaceChildren(
      ...TOP_COLUMNS.map((c) =>
        sortHeader({
          label: c.label,
          align: c.align,
          active: topState.sort.key === c.key,
          dir: topState.sort.dir,
          extraClass: `bg-tint ${c.width ?? ""}`,
          onClick: () => {
            topState.sort = topState.sort.key === c.key
              ? { key: c.key, dir: topState.sort.dir === "asc" ? "desc" : "asc" }
              : { key: c.key, dir: DEFAULT_DIRECTION[c.key] };
            renderTable();
          },
        }),
      ),
    );
    // Only processes with a reading for the chosen column, so the list is never padded with blanks.
    const usable = topState.list.filter((p) => (topState.sort.key === "memory" ? p.memory_bytes != null : topState.sort.key === "cpu" ? p.cpu_percent != null : true));
    const rows = sortProcesses(usable, topState.sort.key, topState.sort.dir).slice(0, TOP_COUNT);
    body.replaceChildren(
      ...rows.map((p) =>
        el("tr", { class: "border-t border-default" }, [
          el("td", { class: "px-3 py-2 text-heading max-w-0" }, el("span", { class: "block truncate", text: p.name.replace(/\.exe$/i, ""), title: p.path ?? "" })),
          el("td", { class: "px-3 py-2 text-right", text: cpuText(p) }),
          el("td", { class: "px-3 py-2 text-right", text: memoryText(p) }),
        ]),
      ),
    );
  }

  async function loadTop() {
    const result = await listProcesses();
    cores = result.logical_cores;
    topState.list = result.processes;
    renderTable();
  }

  try {
    await loadTop().catch(() => {});
    render(await getPerformance());
  } catch (error) {
    root.append(createCard({ title: "Monitor", children: el("p", { text: error?.message ?? "The readings could not be taken." }) }));
    return root;
  }

  root.append(
    el("div", { class: "grid gap-4 grid-cols-1 min-[820px]:grid-cols-3" }, [cpu.element, memory.element, disk.element]),
    status,
    createCard({
      title: "Apps using the most",
      children: el("div", { class: "border border-default rounded-md bg-page overflow-hidden" },
        el("table", { class: "w-full table-fixed text-cell border-collapse" }, [
          el("caption", { class: "sr-only", text: "Apps using the most processor and memory" }),
          el("thead", {}, head),
          body,
        ])),
    }),
    infoCaption(`Disk shows the drive Windows is on. Readings come from Windows' own counters. Up to ${HISTORY} readings are kept while this page is open, and only in memory.`),
  );

  let failures = 0;
  let topTimer = null;
  const stopAll = () => {
    clearInterval(timer);
    clearInterval(topTimer);
  };
  const timer = setInterval(async () => {
    if (!root.isConnected) {
      stopAll();
      return;
    }
    try {
      render(await getPerformance());
      failures = 0;
    } catch {
      failures += 1;
      if (failures >= MAX_POLL_FAILURES) {
        stopAll();
        status.textContent = "Live updates stopped. Open this page again to retry.";
      }
    }
  }, POLL_MS);
  topTimer = setInterval(() => {
    if (root.isConnected) loadTop().catch(() => {});
  }, PROCESS_POLL_MS);

  return root;
}
