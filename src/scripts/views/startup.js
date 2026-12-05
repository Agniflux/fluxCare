import { filterStartup, startupConfirm, startupCounts, startupNote, startupSummary } from "../startup-model.js";
import { confirmDialog, createBadge, createButton, createCard, el, pageHeader, toast } from "../components.js";
import { listStartupEntries, setStartupEnabled } from "../ipc.js";

export async function renderStartup() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px]" }, [
    pageHeader("Startup", "Programs that start with Windows. Turning one off does not remove it, and you can turn it back on here."),
  ]);

  const state = { list: [], query: "", filter: "all", selected: null, busy: false };

  const summary = el("p", { class: "m-0 text-body-subtle", role: "status", "aria-live": "polite" });
  const search = el("input", {
    type: "search",
    placeholder: "Search by name, company or path",
    "aria-label": "Search startup programs",
    class: "w-full max-w-[320px] px-3 py-2 rounded-md border border-control bg-page text-heading",
  });
  const filter = el("select", { "aria-label": "Show", class: "px-3 py-2 rounded-md border border-control bg-page text-heading" }, [
    el("option", { value: "all", text: "All entries" }),
    el("option", { value: "on", text: "Starting with Windows" }),
    el("option", { value: "off", text: "Turned off" }),
  ]);
  const refreshButton = createButton({ label: "Refresh", variant: "secondary", iconName: "refresh-cw", onClick: () => reload() });
  const body = el("tbody");
  const detail = el("div");

  const selectedEntry = () => state.list.find((e) => e.id === state.selected) ?? null;

  function renderRows() {
    const visible = filterStartup(state.list, state.query, state.filter);
    body.replaceChildren(
      ...visible.map((entry) => {
        const selected = entry.id === state.selected;
        return el(
          "tr",
          {
            class: `cursor-pointer border-t border-default hover:bg-nav-hover ${selected ? "bg-nav-hover" : ""}`,
            "aria-selected": String(selected),
            tabindex: "0",
            onClick: () => select(entry),
            onKeydown: (event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                select(entry);
              }
            },
          },
          [
            el("td", { class: "px-3 py-1.5 text-heading" }, [
              entry.name,
              entry.file_exists === false ? el("span", { class: "ml-2" }, createBadge("Missing file", "info")) : null,
            ]),
            el("td", { class: "px-3 py-1.5", text: entry.publisher ?? "-" }),
            el("td", { class: "px-3 py-1.5", text: entry.source }),
            el("td", { class: "px-3 py-1.5", text: entry.enabled ? "On" : "Off" }),
          ],
        );
      }),
    );
    summary.textContent = startupSummary(visible.length, startupCounts(state.list));
  }

  function renderDetail() {
    const entry = selectedEntry();
    if (!entry) {
      detail.replaceChildren(el("p", { class: "m-0 text-caption text-body-subtle", text: "Select a program to turn it on or off." }));
      return;
    }
    const note = startupNote(entry);
    detail.replaceChildren(
      createCard({
        title: entry.name,
        children: [
          el("dl", { class: "grid grid-cols-[max-content_1fr] gap-x-6 gap-y-1 m-0 text-caption" }, [
            ["Company", entry.publisher ?? "Unknown"],
            ["Found in", entry.source],
            ["Runs", entry.command],
          ].flatMap(([term, value]) => [el("dt", { class: "text-body-subtle", text: term }), el("dd", { class: "m-0 text-heading break-all", text: value })])),
          note ? el("p", { class: "m-0 text-caption text-body-subtle", text: note }) : null,
          el("div", { class: "flex flex-wrap items-center gap-2" }, [
            createButton({
              label: entry.enabled ? "Turn off" : "Turn on",
              variant: entry.enabled ? "danger" : "primary",
              disabled: state.busy,
              onClick: () => toggle(entry),
            }),
          ]),
        ],
      }),
    );
  }

  function render() {
    renderRows();
    renderDetail();
  }

  function select(entry) {
    state.selected = entry.id;
    render();
  }

  async function reload() {
    state.list = await listStartupEntries();
    if (state.selected && !selectedEntry()) state.selected = null;
    render();
  }

  async function toggle(entry) {
    const enable = !entry.enabled;
    const ok = await confirmDialog({
      title: enable ? "Turn on?" : "Turn off?",
      message: startupConfirm(entry, enable),
      confirmLabel: enable ? "Turn on" : "Turn off",
      destructive: !enable,
    });
    if (!ok) return;
    state.busy = true;
    render();
    try {
      await setStartupEnabled(entry.id, enable);
      toast(`${entry.name} is now ${enable ? "on" : "off"}.`, "success");
    } catch (error) {
      toast(error?.message ?? "That did not work.", "error");
    }
    state.busy = false;
    try {
      await reload();
    } catch {
      render();
    }
  }

  search.addEventListener("input", () => {
    state.query = search.value;
    renderRows();
  });
  filter.addEventListener("change", () => {
    state.filter = filter.value;
    renderRows();
  });

  try {
    await reload();
  } catch (error) {
    root.append(createCard({ title: "Startup", children: el("p", { text: error?.message ?? "The startup list could not be read." }) }));
    return root;
  }

  const head = ["Name", "Company", "Found in", "Status"].map((label) =>
    el("th", { scope: "col", class: "sticky top-0 px-3 py-2 bg-tint font-normal text-left", text: label }),
  );
  root.append(
    el("div", { class: "flex flex-wrap items-center gap-3" }, [search, filter, refreshButton]),
    summary,
    el("div", { class: "max-h-[44vh] overflow-auto border border-default rounded-md" },
      el("table", { class: "w-full text-cell border-collapse" }, [el("thead", {}, el("tr", {}, head)), body])),
    detail,
    el("p", { class: "m-0 text-caption text-body-subtle" },
      "Changes take effect the next time you sign in. Each change is written to a local log. Scheduled tasks and context-menu entries are not covered yet."),
  );
  render();
  return root;
}
