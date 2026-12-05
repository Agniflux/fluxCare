import {
  DEFAULT_DIRECTION,
  canEndProcess,
  cpuText,
  endProcessMessage,
  filterProcesses,
  memoryText,
  processKey,
  processTotals,
  sortProcesses,
} from "../manage-model.js";
import { confirmDialog, createBadge, createButton, createCard, createNotice, createSearch, el, pageHeader, sortHeader, toast } from "../components.js";
import { formatBytes } from "../format.js";
import { endProcess, listProcesses } from "../ipc.js";

const POLL_MS = 3000;
const MAX_POLL_FAILURES = 3;

const COLUMNS = [
  { key: "name", label: "Name", align: "left" },
  { key: "pid", label: "PID", align: "right", width: "w-[72px]" },
  { key: "cpu", label: "CPU", align: "right", width: "w-[72px]" },
  { key: "memory", label: "Memory", align: "right", width: "w-24" },
  { key: "user", label: "User", align: "left", width: "w-[104px]" },
];

export async function renderProcesses() {
  const root = el("div", { class: "flex flex-col gap-3 max-w-[1000px] [&>header]:mb-3" }, [
    pageHeader("Processes", "Programs and background tasks running now. Readings are live; nothing here is sample data."),
  ]);

  const state = { list: [], sort: { key: "memory", dir: "desc" }, query: "", selected: null, busy: false, cores: 1 };

  const summary = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const searchField = createSearch({ label: "Search processes", placeholder: "Search by name, PID, user or path", width: "flex-1 min-w-60 max-w-[400px]" });
  const search = searchField.input;
  const endButton = createButton({ label: "End task", variant: "danger", iconName: "x", disabled: true, onClick: () => endSelected() });
  endButton.classList.add("ml-auto");
  const note = el("div", { class: "flex flex-col gap-3" });
  const head = el("tr", { class: "h-9" });
  const body = el("tbody");

  function headerCell(column) {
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
    body.replaceChildren(
      ...visible.map((p) => {
        const selected = processKey(p) === state.selected;
        const cells = [
          el("td", { class: "px-3 py-1 text-heading max-w-0", title: p.path ?? "" },
            el("div", { class: "flex items-center gap-2 min-w-0" }, [
              el("span", { class: "truncate", text: p.name }),
              p.critical ? createBadge("Protected") : null,
            ])),
          el("td", { class: "px-3 py-1 text-right", text: String(p.pid) }),
          el("td", { class: "px-3 py-1 text-right", text: cpuText(p) }),
          el("td", { class: "px-3 py-1 text-right text-heading whitespace-nowrap", text: memoryText(p) }),
          el("td", { class: "px-3 py-1 truncate max-w-[104px]", text: p.user ?? "-", title: p.user ?? "" }),
        ];
        return el(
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
          cells,
        );
      }),
    );
    const totals = processTotals(state.list);
    const shown = processTotals(visible);
    const query = state.query.trim();
    summary.textContent = query
      ? `${visible.length} of ${totals.count} processes match \u201c${query}\u201d, ${formatBytes(shown.memory)} of memory in use by them. Updated every 3 seconds.`
      : `${visible.length} of ${totals.count} processes, ${formatBytes(totals.memory)} of memory in use by them. Updated every 3 seconds.`;
    const current = selectedProcess();
    endButton.disabled = state.busy || !canEndProcess(current);
    if (!current) {
      note.replaceChildren(el("p", { class: "m-0 text-body-subtle", text: "Select a process to end it." }));
    } else {
      const line = el("p", { class: "m-0 text-heading break-all", text: `Selected: ${current.name} (${current.pid})${current.path ? `, ${current.path}` : ""}` });
      if (current.critical) {
        note.replaceChildren(
          line,
          createNotice({
            title: "Windows needs this process, so End task is off.",
            message: `${current.name} is part of Windows or of fluxCare itself. Ending it could make Windows unstable.`,
          }),
        );
      } else {
        note.replaceChildren(line);
      }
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

  search.addEventListener("input", () => {
    state.query = search.value;
    render();
  });

  try {
    await refresh();
  } catch (error) {
    root.append(createCard({ title: "Processes", children: el("p", { text: error?.message ?? "The process list could not be read." }) }));
    return root;
  }

  const table = el("div", { class: "max-h-[58vh] overflow-auto border border-default rounded-md" },
    el("table", { class: "w-full table-fixed text-cell border-collapse" }, [el("thead", {}, head), body]));
  root.append(
    el("div", { class: "flex flex-wrap items-center gap-3" }, [searchField.element, endButton]),
    summary,
    table,
    note,
    el("p", { class: "m-0 text-caption text-body-subtle" },
      "CPU is the share of the whole processor since the last reading. Disk and network use per process are not shown yet."),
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
