import {
  SERVICE_DEFAULT_DIRECTION,
  SETTABLE_START_TYPES,
  filterServices,
  serviceActionMessage,
  serviceActions,
  serviceCounts,
  startTypeLabel,
  sortServices,
  startTypeMessage,
  stateIcon,
  stateLabel,
  requestProcessFocus,
} from "../manage-model.js";
import {
  confirmDialog,
  createBadge,
  createButton,
  createCard,
  createSearch,
  createSelect,
  el,
  factList,
  icon,
  infoCaption,
  pageHeader,
  sortHeader,
  toast,
} from "../components.js";
import { controlService, listServices, openWindowsTool, setServiceStartType } from "../ipc.js";
import { hashForRoute } from "../routes.js";

const COLUMNS = [
  { key: "name", label: "Name", align: "left" },
  { key: "status", label: "Status", align: "left", width: "w-32" },
  { key: "start", label: "Start type", align: "left", width: "w-42" },
  { key: "pid", label: "PID", align: "right", width: "w-[72px]" },
];

const DOT_TONES = { success: "bg-status-success", warning: "bg-status-warning", neutral: "bg-default" };

/** Status with a small filled icon. The text label is always there, so colour is never the only cue. */
function statusCell(state) {
  const look = stateIcon(state);
  const glyph = icon(look.icon);
  glyph.classList.add("size-2.5", look.tone === "neutral" ? "text-heading" : "text-on-warning");
  return el("span", { class: "inline-flex items-center gap-1.5 text-heading" }, [
    el("span", { class: `inline-flex items-center justify-center shrink-0 size-4 rounded-full ${DOT_TONES[look.tone]}`, "aria-hidden": "true" }, glyph),
    stateLabel(state),
  ]);
}

export async function renderServices() {
  const root = el("div", { class: "flex flex-col gap-3 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px] [&>header]:mb-3" }, [
    pageHeader("Services", "Windows services and their settings. Changing one needs administrator rights and your confirmation."),
  ]);

  const state = { list: [], query: "", filter: "all", selected: null, busy: false, sort: { key: "name", dir: "asc" } };

  const summary = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const searchField = createSearch({ label: "Search services", placeholder: "Search by name or description", width: "flex-1 min-w-55 max-w-[360px]" });
  const search = searchField.input;
  const filterField = createSelect({
    label: "Show",
    value: "all",
    width: "w-42",
    options: [
      { value: "all", text: "All services" },
      { value: "running", text: "Running" },
      { value: "stopped", text: "Stopped" },
    ],
  });
  const filter = filterField.select;
  const refreshButton = createButton({ label: "Refresh", variant: "secondary", iconName: "refresh-cw", onClick: () => reload() });
  const openTool = (tool, label) => () => openWindowsTool(tool).catch((e) => toast(e?.message ?? `${label} could not be opened.`, "error"));
  const servicesToolButton = createButton({ label: "Open Services", variant: "secondary", iconName: "external-link", onClick: openTool("services", "Services") });
  const eventsToolButton = createButton({ label: "Open Event Viewer", variant: "secondary", iconName: "external-link", onClick: openTool("event_viewer", "Event Viewer") });
  const head = el("tr", { class: "h-9" });
  const body = el("tbody");
  const detail = el("div");

  function selectedService() {
    return state.list.find((s) => s.name === state.selected) ?? null;
  }

  function renderHead() {
    head.replaceChildren(
      ...COLUMNS.map((column) => {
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
              : { key: column.key, dir: SERVICE_DEFAULT_DIRECTION[column.key] };
            renderRows();
          },
        });
      }),
    );
  }

  function renderRows() {
    renderHead();
    const visible = sortServices(filterServices(state.list, state.query, state.filter), state.sort.key, state.sort.dir);
    body.replaceChildren(
      ...visible.map((s) => {
        const selected = s.name === state.selected;
        return el(
          "tr",
          {
            class: `h-8 cursor-pointer border-b border-default last:border-b-0 hover:bg-nav-hover ${selected ? "bg-nav-hover" : ""}`,
            "aria-selected": String(selected),
            tabindex: "0",
            onClick: () => select(s),
            onKeydown: (event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                select(s);
              }
            },
          },
          [
            el("td", { class: "px-3 py-1 text-heading max-w-0" },
              el("div", { class: "flex items-center gap-2 min-w-0" }, [
                el("span", { class: "truncate", text: s.display_name }),
                s.critical ? createBadge("Protected") : null,
              ])),
            el("td", { class: "px-3 py-1" }, statusCell(s.state)),
            el("td", { class: "px-3 py-1", text: startTypeLabel(s.start_type) }),
            el("td", { class: "px-3 py-1 text-right", text: s.pid ? String(s.pid) : "-" }),
          ],
        );
      }),
    );
    const counts = serviceCounts(state.list);
    summary.textContent = `${visible.length} shown. ${counts.running} of ${counts.total} services are running.`;
  }

  function renderDetail() {
    const s = selectedService();
    if (!s) {
      detail.replaceChildren(el("p", { class: "m-0 text-caption text-body-subtle", text: "Select a service to see its details and options." }));
      return;
    }
    const can = serviceActions(s);
    const disabled = (allowed) => state.busy || !allowed;
    const typeField = createSelect({
      id: "service-start-type",
      value: s.start_type,
      disabled: disabled(can.change),
      width: "w-46",
      options: SETTABLE_START_TYPES.map((type) => ({ value: type, text: startTypeLabel(type) })),
    });
    const typeSelect = typeField.select;
    const facts = factList([
      ["Name", s.name],
      ["Runs as", s.account ?? "-"],
      ["Program path", s.binary_path ?? "-"],
    ]);
    facts.classList.add("text-cell", "[&_dd]:break-all");
    detail.replaceChildren(
      createCard({
        title: s.display_name,
        children: [
          el("p", { class: "m-0 -mt-2", text: s.description ?? "No description." }),
          facts,
          can.reason ? el("p", { class: "m-0 text-caption text-body-subtle", text: can.reason }) : null,
          s.pid
            ? createButton({
                label: "Go to its process",
                variant: "secondary",
                iconName: "arrow-right",
                onClick: () => {
                  requestProcessFocus(s.pid);
                  window.location.hash = hashForRoute("processes");
                },
              })
            : null,
          // Two groups: run controls on the left, start type on the right, split by a divider.
          el("div", { class: "flex flex-wrap items-center gap-x-4 gap-y-3 pt-3 border-t border-default" }, [
            el("div", { class: "flex flex-wrap items-center gap-2", role: "group", "aria-label": "Run" }, [
              createButton({ label: "Start", variant: "secondary", iconName: "play", disabled: disabled(can.start), onClick: () => act(s, "start") }),
              createButton({ label: "Stop", variant: "secondary", iconName: "square", disabled: disabled(can.stop), onClick: () => act(s, "stop") }),
              createButton({ label: "Restart", variant: "secondary", iconName: "rotate-ccw", disabled: disabled(can.restart), onClick: () => act(s, "restart") }),
            ]),
            el("span", { class: "hidden min-[720px]:block h-7 w-px bg-default", "aria-hidden": "true" }),
            el("div", { class: "flex flex-wrap items-center gap-2" }, [
              el("label", { for: "service-start-type", class: "text-cell text-heading", text: "Start type" }),
              typeField.element,
              createButton({
                label: "Apply",
                disabled: disabled(can.change),
                onClick: () => changeType(s, typeSelect.value),
              }),
            ]),
          ]),
        ],
      }),
    );
  }

  function render() {
    renderRows();
    renderDetail();
  }

  function select(s) {
    state.selected = s.name;
    render();
  }

  async function reload() {
    const list = await listServices();
    state.list = list;
    if (state.selected && !selectedService()) state.selected = null;
    render();
  }

  async function run(work, doneText) {
    state.busy = true;
    render();
    try {
      await work();
      toast(doneText, "success");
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

  async function act(s, action) {
    const ok = await confirmDialog({
      title: action === "start" ? "Start service?" : action === "stop" ? "Stop service?" : "Restart service?",
      message: serviceActionMessage(s, action),
      confirmLabel: action === "start" ? "Start" : action === "stop" ? "Stop" : "Restart",
      destructive: action !== "start",
      confirmIcon: action === "start" ? "play" : action === "stop" ? "square" : "rotate-ccw",
    });
    if (!ok) return;
    await run(() => controlService(s.name, action), `${s.display_name}: done.`);
  }

  async function changeType(s, startType) {
    if (startType === s.start_type) {
      toast("That is already the start type.", "info");
      return;
    }
    const ok = await confirmDialog({
      title: "Change start type?",
      message: startTypeMessage(s, startType),
      confirmLabel: "Change start type",
    });
    if (!ok) return;
    await run(async () => {
      await setServiceStartType(s.name, startType);
    }, `${s.display_name}: the start type is now ${startTypeLabel(startType)}.`);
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
    root.append(createCard({ title: "Services", children: el("p", { text: error?.message ?? "The service list could not be read." }) }));
    return root;
  }

  root.append(
    el("div", { class: "flex flex-wrap items-center gap-3" }, [searchField.element, filterField.element, refreshButton, servicesToolButton, eventsToolButton]),
    summary,
    el("div", { class: "max-h-[40vh] overflow-auto border border-default rounded-md" },
      el("table", { class: "w-full table-fixed text-cell border-collapse" }, [el("thead", {}, head), body])),
    detail,
    infoCaption("Starting, stopping and changing services needs administrator rights. If Windows refuses, start fluxCare as administrator."),
  );
  render();
  return root;
}
