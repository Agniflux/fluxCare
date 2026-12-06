import { createBadge, createCard, createMeter, el, emptyState, factList, pageHeader } from "../components.js";
import {
  diskKindLabel,
  formatBuild,
  formatBytes,
  formatDuration,
  formatPercent,
  isLowSpace,
  orNotAvailable,
} from "../format.js";
import { getAppInfo, getLiveUsage, getSystemSnapshot } from "../ipc.js";

const POLL_MS = 2000;
const MAX_POLL_FAILURES = 3;

const PROMISES = [
  "Free and open source.",
  "No advertisements and no bundled software.",
  "No telemetry or analytics.",
  "Nothing is deleted without a preview and your confirmation.",
];

function memoryText(memory) {
  return `${formatBytes(memory.used_bytes)} of ${formatBytes(memory.total_bytes)} used`;
}

function errorCard(title, error) {
  return createCard({ title, children: el("p", { text: error?.message ?? "This information could not be read." }) });
}

function windowsCard(os) {
  return createCard({
    title: "Windows",
    children: factList([
      ["Edition", orNotAvailable(os.name)],
      ["Version", orNotAvailable(os.display_version)],
      ["Build", formatBuild(os.build_number, os.build_revision)],
      ["Architecture", os.arch],
      ["Running for", formatDuration(os.uptime_seconds)],
    ]),
  });
}

function deviceCard(machine) {
  return createCard({
    title: "Device",
    children: factList([
      ["Manufacturer", orNotAvailable(machine.manufacturer)],
      ["Model", orNotAvailable(machine.model)],
      ["BIOS version", orNotAvailable(machine.bios_version)],
    ]),
  });
}

function storageCard(disks) {
  if (disks.length === 0) {
    return createCard({
      title: "Storage",
      children: emptyState({ iconName: "hard-drive", title: "No drives found", message: "Windows did not report any drives with a size." }),
    });
  }
  const list = el("div", { class: "flex flex-col gap-4" });
  for (const disk of disks) {
    const used = disk.total_bytes - disk.free_bytes;
    const percent = (used / disk.total_bytes) * 100;
    const name = disk.label ? `${disk.mount} ${disk.label}` : disk.mount;
    const meter = createMeter({
      label: name,
      percent,
      text: `${formatBytes(disk.free_bytes)} free of ${formatBytes(disk.total_bytes)}`,
    });
    const meta = el("div", { class: "flex flex-wrap items-center gap-x-3 gap-y-2 text-caption text-body-subtle" }, [
      el("span", { text: diskKindLabel(disk.kind) }),
      disk.file_system ? el("span", { text: disk.file_system }) : null,
      isLowSpace(disk.free_bytes, disk.total_bytes) ? createBadge("Low free space", "info") : null,
    ]);
    list.append(el("div", { class: "flex flex-col gap-2" }, [meter.element, meta]));
  }
  return createCard({ title: "Storage", children: list });
}

/**
 * Builds the Processor and Memory cards and keeps their meters live while the
 * page is on screen. Polling stops when the page is removed from the document
 * or after repeated failures.
 */
function liveCards(snapshot) {
  const cpuMeter = createMeter({ label: "CPU use", percent: null, text: "Measuring..." });
  const memoryMeter = createMeter({
    label: "Memory use",
    percent: snapshot.memory.used_percent,
    text: memoryText(snapshot.memory),
  });

  const processor = createCard({
    title: "Processor",
    children: [
      factList([
        ["Model", orNotAvailable(snapshot.cpu.name)],
        ["Logical processors", snapshot.cpu.logical_cores > 0 ? String(snapshot.cpu.logical_cores) : "Not available"],
      ]),
      cpuMeter.element,
    ],
  });
  const memory = createCard({
    title: "Memory",
    children: [
      memoryMeter.element,
      factList([
        ["Installed", formatBytes(snapshot.memory.total_bytes)],
        ["In use", formatBytes(snapshot.memory.used_bytes)],
        ["Available", formatBytes(snapshot.memory.available_bytes)],
      ]),
    ],
  });

  let failures = 0;
  const timer = setInterval(async () => {
    if (!processor.isConnected) {
      clearInterval(timer);
      return;
    }
    try {
      const usage = await getLiveUsage();
      failures = 0;
      cpuMeter.update(usage.cpu_percent, formatPercent(usage.cpu_percent));
      memoryMeter.update(usage.memory.used_percent, memoryText(usage.memory));
    } catch {
      failures += 1;
      if (failures >= MAX_POLL_FAILURES) {
        clearInterval(timer);
        cpuMeter.update(null, "Live updates stopped");
      }
    }
  }, POLL_MS);

  return [processor, memory];
}

export async function renderOverview() {
  const root = el("div", { class: "flex flex-col gap-6 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px]" }, [
    pageHeader("Overview", "Readings from this PC. Nothing here is sample data."),
  ]);

  const [snapshotResult, appResult] = await Promise.allSettled([getSystemSnapshot(), getAppInfo()]);

  if (snapshotResult.status === "fulfilled") {
    const snapshot = snapshotResult.value;
    const [processor, memory] = liveCards(snapshot);
    root.append(
      el("div", { class: "grid grid-cols-[repeat(auto-fit,minmax(320px,1fr))] gap-4" }, [windowsCard(snapshot.os), deviceCard(snapshot.machine), processor, memory]),
      storageCard(snapshot.disks),
    );
  } else {
    root.append(errorCard("System information", snapshotResult.reason));
  }

  const about =
    appResult.status === "fulfilled"
      ? createCard({
          title: "This app",
          children: factList([
            ["Name", appResult.value.name],
            ["Version", appResult.value.version],
            ["Build", appResult.value.debug_build ? "Debug" : "Release"],
          ]),
        })
      : errorCard("This app", appResult.reason);
  const promises = createCard({
    title: "Our commitments",
    children: el("ul", { class: "m-0 pl-5 list-disc flex flex-col gap-1" }, PROMISES.map((text) => el("li", { text }))),
  });
  root.append(el("div", { class: "grid grid-cols-[repeat(auto-fit,minmax(320px,1fr))] gap-4" }, [about, promises]));
  return root;
}
