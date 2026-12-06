import {
  DEFAULT_DIRECTION,
  canEndProcess,
  PRIORITIES,
  affinityCpus,
  cpuText,
  diskText,
  endProcessMessage,
  filterProcesses,
  groupProcesses,
  memoryText,
  priorityText,
  processKey,
  processMenu,
  processTotals,
  sortProcesses,
  statusText,
  takeProcessFocus,
} from "../manage-model.js";
import { attachContextMenu, showContextMenu } from "../context-menu.js";
import { confirmDialog, createBadge, createButton, createCard, createCheckbox, createNotice, createSearch, createSelect, el, formDialog, icon, pageHeader, sortHeader, toast } from "../components.js";
import { formatBytes } from "../format.js";
import {
  endProcess,
  listProcesses,
  openProcessLocation,
  restartAsAdministrator,
  setProcessAffinity,
  setProcessPriority,
} from "../ipc.js";

const POLL_MS = 3000;
const MAX_POLL_FAILURES = 3;

const COLUMNS = [
  { key: "name", label: "Name", align: "left" },
  { key: "pid", label: "PID", align: "right", width: "w-[72px]" },
  { key: "status", label: "Status", align: "left", width: "w-[124px]" },
  { key: "cpu", label: "CPU", align: "right", width: "w-[64px]" },
  { key: "memory", label: "Memory", align: "right", width: "w-24" },
  { key: "disk", label: "Disk", align: "right", width: "w-24" },
  { key: "user", label: "User", align: "left", width: "w-[96px]" },
  { key: "menu", label: "", align: "right", width: "w-10", plain: true },
];

export async function renderProcesses() {
  const root = el("div", { class: "flex flex-col gap-3 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px] [&>header]:mb-3" }, [
    pageHeader("Processes", "Programs and background tasks running now. Readings are live; nothing here is sample data."),
  ]);

  const state = { list: [], sort: { key: "memory", dir: "desc" }, query: "", selected: null, busy: false, cores: 1, grouped: true, elevated: true };

  const summary = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const searchField = createSearch({ label: "Search processes", placeholder: "Search by name, PID, user or path", width: "flex-1 min-w-60 max-w-[400px]" });
  const search = searchField.input;
  const groupField = createSelect({
    label: "View",
    value: "groups",
    width: "w-48",
    options: [
      { value: "groups", text: "Group by type" },
      { value: "flat", text: "One list" },
    ],
  });
  const adminBar = el("div");
  const endButton = createButton({ label: "End task", variant: "danger", iconName: "x", disabled: true, onClick: () => endSelected() });
  endButton.classList.add("ml-auto");
  const note = el("div", { class: "flex flex-col gap-3" });
  const head = el("tr", { class: "h-9" });
  const body = el("tbody");

  function headerCell(column) {
    if (column.plain) return el("th", { scope: "col", class: `sticky top-0 z-[1] bg-tint border-b border-default ${column.width}`, "aria-label": "Options" });
    const active = state.sort.key === column.key;
    return sortHeader({
      label: column.label,
      align: column.align,
      active,
      dir: state.sort.dir,
      extraClass: `sticky top-0 z-[1] bg-tint border-b border-default ${column.width ?? ""}`,
      onClick: () => {
        state.sort = active
          ? { key: column.key, dir: state.sort.dir === "asc" ? "desc" : "asc" }
          : { key: column.key, dir: DEFAULT_DIRECTION[column.key] };
        render();
      },
    });
  }

  function selectedProcess() {
    return state.list.find((p) => processKey(p) === state.selected) ?? null;
  }

  function render() {
    head.replaceChildren(...COLUMNS.map(headerCell));
    const visible = sortProcesses(filterProcesses(state.list, state.query), state.sort.key, state.sort.dir);
    const sections = state.grouped ? groupProcesses(visible) : [{ id: "all", label: null, items: visible }];
    body.replaceChildren(
      ...sections.flatMap((section) => [
        section.label
          ? el("tr", { class: "bg-tint border-b border-default" }, el("th", { scope: "colgroup", colspan: String(COLUMNS.length), class: "px-3 py-1.5 text-left font-normal text-heading", text: `${section.label} (${section.items.length})` }))
          : null,
        ...section.items.map((p) => processRow(p)),
      ]).filter(Boolean),
    );
    renderSummary(visible);
  }

  function menuFor(p) {
    return processMenu(p, {
      busy: state.busy,
      onEnd: () => { state.selected = processKey(p); endSelected(); },
      onPriority: choosePriority,
      onAffinity: chooseAffinity,
      onLocation: showLocation,
      onCopyPath: copy,
      onCopyName: copy,
    });
  }

  async function copy(text) {
    try {
      await navigator.clipboard.writeText(text);
      toast("Copied.", "success");
    } catch {
      toast("Could not copy.", "error");
    }
  }

  function processRow(p) {
    const selected = processKey(p) === state.selected;
    const menuButton = el(
      "button",
      {
        type: "button",
        class: "inline-flex items-center justify-center size-7 rounded-md text-heading cursor-pointer hover:bg-nav-hover",
        "aria-label": `More options for ${p.name}`,
        "aria-haspopup": "menu",
        onClick: (event) => {
          event.stopPropagation();
          state.selected = processKey(p);
          const box = event.currentTarget.getBoundingClientRect();
          showContextMenu(menuFor(p), box.right - 8, box.bottom);
        },
      },
      icon("ellipsis"),
    );
    const row = el(
      "tr",
      {
        class: `h-8 cursor-pointer border-b border-default hover:bg-nav-hover ${selected ? "bg-nav-hover" : ""}`,
        "aria-selected": String(selected),
        tabindex: "0",
        onClick: () => select(p),
        onKeydown: (event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            select(p);
          }
        },
      },
      [
        el("td", { class: "px-3 py-1 text-heading max-w-0", title: p.path ?? "" },
          el("div", { class: "flex items-center gap-2 min-w-0" }, [
            el("span", { class: "truncate", text: p.name }),
            p.critical ? createBadge("Protected") : null,
          ])),
        el("td", { class: "px-3 py-1 text-right", text: String(p.pid) }),
        el("td", { class: "px-3 py-1 truncate", text: statusText(p) }),
        el("td", { class: "px-3 py-1 text-right", text: cpuText(p) }),
        el("td", { class: "px-3 py-1 text-right text-heading whitespace-nowrap", text: memoryText(p) }),
        el("td", { class: "px-3 py-1 text-right whitespace-nowrap", text: diskText(p) }),
        el("td", { class: "px-3 py-1 truncate max-w-[96px]", text: p.user ?? "-", title: p.user ?? "" }),
        el("td", { class: "px-1 py-0.5 text-right" }, menuButton),
      ],
    );
    attachContextMenu(row, () => {
      state.selected = processKey(p);
      render();
      return menuFor(p);
    });
    return row;
  }

  function renderSummary(visible) {
    const totals = processTotals(state.list);
    const shown = processTotals(visible);
    const query = state.query.trim();
    summary.textContent = query
      ? `${visible.length} of ${totals.count} processes match \u201c${query}\u201d, ${formatBytes(shown.memory)} of memory in use by them. Updated every 3 seconds.`
      : `${visible.length} of ${totals.count} processes, ${formatBytes(totals.memory)} of memory in use by them. Updated every 3 seconds.`;
    const current = selectedProcess();
    endButton.disabled = state.busy || !canEndProcess(current);
    adminBar.replaceChildren(
      ...(state.elevated
        ? []
        : [
            createNotice({
              title: "fluxCare is running without administrator rights.",
              message: "Some processes cannot be changed or fully read. Restart with administrator rights to manage them; Windows will ask you first.",
            }),
            createButton({ label: "Restart as administrator", variant: "secondary", iconName: "shield", onClick: () => elevate() }),
          ]),
    );
    if (!current) {
      note.replaceChildren(el("p", { class: "m-0 text-body-subtle", text: "Select a process to end it, or right-click it for more options." }));
      return;
    }
    const line = el("p", { class: "m-0 text-heading break-all", text: `Selected: ${current.name} (${current.pid})${current.path ? `, ${current.path}` : ""}` });
    const cpus = affinityCpus(current.affinity, state.cores);
    const facts = el("p", { class: "m-0 text-caption text-body-subtle", text: [
      `${current.threads} threads`,
      current.handles == null ? null : `${current.handles} handles`,
      `priority ${priorityText(current)}`,
      cpus.length > 0 ? (cpus.length === state.cores ? "all CPUs" : `CPUs ${cpus.join(", ")}`) : null,
    ].filter(Boolean).join(", ") });
    const parts = [line, facts];
    if (current.critical) {
      parts.push(createNotice({
        title: "Windows needs this process, so changing it is off.",
        message: `${current.name} is part of Windows or of fluxCare itself. Ending it could make Windows unstable.`,
      }));
    }
    note.replaceChildren(...parts);
  }

  async function runChange(task, doneText) {
    state.busy = true;
    render();
    try {
      await task();
      toast(doneText, "success");
    } catch (error) {
      toast(error?.message ?? "That did not work.", "error");
    }
    state.busy = false;
    try {
      await refresh();
    } catch {
      render();
    }
  }

  async function choosePriority(p) {
    let chosen = p.priority === "realtime" ? "normal" : (p.priority ?? "normal");
    const group = el("div", { class: "flex flex-col gap-2", role: "radiogroup", "aria-label": "Priority" },
      PRIORITIES.map((level) => {
        const input = el("input", { type: "radio", name: "priority", value: level.id, class: "size-4 accent-[var(--color-brand)]" });
        input.checked = level.id === chosen;
        input.addEventListener("change", () => { chosen = level.id; });
        return el("label", { class: "inline-flex items-center gap-2 cursor-pointer text-heading" }, [input, level.label]);
      }));
    const ok = await formDialog({
      title: `Priority for ${p.name}`,
      message: "A higher priority gives this program more processor time when the PC is busy. A lower one lets other programs go first. It resets when the program closes.",
      content: group,
      confirmLabel: "Apply",
    });
    if (!ok || chosen === p.priority) return;
    await runChange(() => setProcessPriority(p.pid, p.start_key, p.name, chosen), `${p.name} now runs at ${PRIORITIES.find((l) => l.id === chosen).label.toLowerCase()} priority.`);
  }

  async function chooseAffinity(p) {
    const ticked = new Set(affinityCpus(p.affinity, state.cores));
    const boxes = Array.from({ length: Math.min(state.cores, 64) }, (_, i) =>
      createCheckbox({ label: `CPU ${i}`, checked: ticked.has(i), onChange: (on) => (on ? ticked.add(i) : ticked.delete(i)) }).element);
    const ok = await formDialog({
      title: `CPUs for ${p.name}`,
      message: "Choose which processor cores this program may use. Leave all ticked for the default. It resets when the program closes.",
      content: el("div", { class: "grid grid-cols-3 gap-2 max-h-64 overflow-auto" }, boxes),
      confirmLabel: "Apply",
      isValid: () => {
        if (ticked.size > 0) return true;
        toast("Choose at least one CPU.", "error");
        return false;
      },
    });
    if (!ok) return;
    await runChange(() => setProcessAffinity(p.pid, p.start_key, p.name, [...ticked].sort((a, b) => a - b)), `${p.name} is limited to ${ticked.size} CPU${ticked.size === 1 ? "" : "s"}.`);
  }

  async function showLocation(p) {
    try {
      await openProcessLocation(p.pid, p.start_key, p.name);
    } catch (error) {
      toast(error?.message ?? "The location could not be opened.", "error");
    }
  }

  async function elevate() {
    const ok = await confirmDialog({
      title: "Restart with administrator rights?",
      message: "fluxCare will close and start again. Windows asks you to allow it. Nothing is changed on your PC by this.",
      confirmLabel: "Restart",
    });
    if (!ok) return;
    try {
      await restartAsAdministrator();
    } catch (error) {
      toast(error?.message ?? "fluxCare could not restart with administrator rights.", "error");
    }
  }

  function select(p) {
    state.selected = processKey(p);
    render();
  }

  async function refresh() {
    const result = await listProcesses();
    state.list = result.processes;
    state.cores = result.logical_cores;
    state.elevated = result.elevated;
    if (state.selected && !selectedProcess()) state.selected = null;
    render();
  }

  async function endSelected() {
    const p = selectedProcess();
    if (!canEndProcess(p)) return;
    const ok = await confirmDialog({
      title: "End this program?",
      message: endProcessMessage(p),
      confirmLabel: "End task",
      destructive: true,
      confirmIcon: "x",
    });
    if (!ok) return;
    state.busy = true;
    render();
    try {
      await endProcess(p.pid, p.start_key, p.name);
      toast(`${p.name} was ended.`, "success");
      state.selected = null;
    } catch (error) {
      toast(error?.message ?? "The process could not be ended.", "error");
    }
    state.busy = false;
    try {
      await refresh();
    } catch {
      render();
    }
  }

  groupField.select.addEventListener("change", () => {
    state.grouped = groupField.select.value === "groups";
    render();
  });
  search.addEventListener("input", () => {
    state.query = search.value;
    render();
  });

  try {
    await refresh();
    const wanted = takeProcessFocus();
    const target = wanted == null ? null : state.list.find((p) => p.pid === wanted);
    if (target) state.selected = processKey(target);
    render();
  } catch (error) {
    root.append(createCard({ title: "Processes", children: el("p", { text: error?.message ?? "The process list could not be read." }) }));
    return root;
  }

  const table = el("div", { class: "max-h-[58vh] overflow-auto border border-default rounded-md" },
    el("table", { class: "w-full table-fixed text-cell border-collapse" }, [el("thead", {}, head), body]));
  root.append(
    el("div", { class: "flex flex-wrap items-center gap-3" }, [searchField.element, groupField.element, endButton]),
    adminBar,
    summary,
    table,
    note,
    el("p", { class: "m-0 text-caption text-body-subtle" },
      "CPU is the share of the whole processor since the last reading. Disk is what the process read and wrote per second. Network use per process is not shown, because Windows only gives it to system-level tracing."),
  );

  let failures = 0;
  const timer = setInterval(async () => {
    if (!root.isConnected) {
      clearInterval(timer);
      return;
    }
    if (state.busy) return;
    try {
      await refresh();
      failures = 0;
    } catch {
      failures += 1;
      if (failures >= MAX_POLL_FAILURES) {
        clearInterval(timer);
        summary.textContent = "Live updates stopped. Open this page again to retry.";
      }
    }
  }, POLL_MS);

  return root;
}
