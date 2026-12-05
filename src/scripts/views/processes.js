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
import { confirmDialog, createBadge, createButton, createCard, el, icon, pageHeader, toast } from "../components.js";
import { formatBytes } from "../format.js";
import { endProcess, listProcesses } from "../ipc.js";

const POLL_MS = 3000;
const MAX_POLL_FAILURES = 3;

const COLUMNS = [
  { key: "name", label: "Name", align: "left" },
  { key: "pid", label: "PID", align: "right" },
  { key: "cpu", label: "CPU", align: "right" },
  { key: "memory", label: "Memory", align: "right" },
  { key: "user", label: "User", align: "left" },
];

export async function renderProcesses() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px]" }, [
    pageHeader("Processes", "Programs and background tasks running now. Readings are live; nothing here is sample data."),
  ]);

  const state = { list: [], sort: { key: "memory", dir: "desc" }, query: "", selected: null, busy: false, cores: 1 };

  const summary = el("p", { class: "m-0 text-body-subtle", role: "status", "aria-live": "polite" });
  const search = el("input", {
    type: "search",
    placeholder: "Search by name, PID, user or path",
    "aria-label": "Search processes",
    class: "w-full max-w-[360px] px-3 py-2 rounded-md border border-control bg-page text-heading",
  });
  const endButton = createButton({ label: "End task", variant: "danger", iconName: "x", disabled: true, onClick: () => endSelected() });
  const note = el("p", { class: "m-0 text-caption text-body-subtle" });
  const head = el("tr");
  const body = el("tbody");

  function headerCell(column) {
    const active = state.sort.key === column.key;
    const button = el(
      "button",
      {
        type: "button",
        class: `inline-flex items-center gap-1 cursor-pointer text-heading ${column.align === "right" ? "flex-row-reverse" : ""}`,
        onClick: () => {
          state.sort =
            active
              ? { key: column.key, dir: state.sort.dir === "asc" ? "desc" : "asc" }
              : { key: column.key, dir: DEFAULT_DIRECTION[column.key] };
          render();
        },
      },
      [column.label, active ? icon(state.sort.dir === "asc" ? "chevron-up" : "chevron-down") : null],
    );
    return el(
      "th",
      {
        scope: "col",
        class: `sticky top-0 px-3 py-2 bg-tint font-normal ${column.align === "right" ? "text-right" : "text-left"}`,
        "aria-sort": active ? (state.sort.dir === "asc" ? "ascending" : "descending") : "none",
      },
      button,
    );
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
          el("td", { class: "px-3 py-1.5 text-heading", title: p.path ?? "" }, [
            p.name,
            p.critical ? el("span", { class: "ml-2" }, createBadge("Protected")) : null,
          ]),
          el("td", { class: "px-3 py-1.5 text-right", text: String(p.pid) }),
          el("td", { class: "px-3 py-1.5 text-right", text: cpuText(p) }),
          el("td", { class: "px-3 py-1.5 text-right", text: memoryText(p) }),
          el("td", { class: "px-3 py-1.5 truncate max-w-[220px]", text: p.user ?? "-", title: p.user ?? "" }),
        ];
        return el(
          "tr",
          {
            class: `cursor-pointer border-t border-default hover:bg-nav-hover ${selected ? "bg-nav-hover" : ""}`,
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
    summary.textContent = `${visible.length} of ${totals.count} processes, ${formatBytes(totals.memory)} of memory in use by them.`;
    const current = selectedProcess();
    endButton.disabled = state.busy || !canEndProcess(current);
    if (!current) note.textContent = "Select a process to end it.";
    else if (current.critical) note.textContent = `${current.name} is needed by Windows (or by fluxCare), so it cannot be ended here.`;
    else note.textContent = `Selected: ${current.name} (${current.pid})${current.path ? `, ${current.path}` : ""}`;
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
    el("table", { class: "w-full text-cell border-collapse" }, [el("thead", {}, head), body]));
  root.append(
    el("div", { class: "flex flex-wrap items-center gap-3" }, [search, endButton]),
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
