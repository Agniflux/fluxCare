import {
  SETTABLE_START_TYPES,
  filterServices,
  serviceActionMessage,
  serviceActions,
  serviceCounts,
  startTypeLabel,
  startTypeMessage,
  stateLabel,
} from "../manage-model.js";
import { confirmDialog, createBadge, createButton, createCard, el, pageHeader, toast } from "../components.js";
import { controlService, listServices, setServiceStartType } from "../ipc.js";

export async function renderServices() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px]" }, [
    pageHeader("Services", "Windows services and their settings. Changing one needs administrator rights and your confirmation."),
  ]);

  const state = { list: [], query: "", filter: "all", selected: null, busy: false };

  const summary = el("p", { class: "m-0 text-body-subtle", role: "status", "aria-live": "polite" });
  const search = el("input", {
    type: "search",
    placeholder: "Search by name or description",
    "aria-label": "Search services",
    class: "w-full max-w-[320px] px-3 py-2 rounded-md border border-control bg-page text-heading",
  });
  const filter = el(
    "select",
    { "aria-label": "Show", class: "px-3 py-2 rounded-md border border-control bg-page text-heading" },
    [
      el("option", { value: "all", text: "All services" }),
      el("option", { value: "running", text: "Running" }),
      el("option", { value: "stopped", text: "Stopped" }),
    ],
  );
  const refreshButton = createButton({ label: "Refresh", variant: "secondary", iconName: "refresh-cw", onClick: () => reload() });
  const body = el("tbody");
  const detail = el("div");

  function selectedService() {
    return state.list.find((s) => s.name === state.selected) ?? null;
  }

  function renderRows() {
    const visible = filterServices(state.list, state.query, state.filter);
    body.replaceChildren(
      ...visible.map((s) => {
        const selected = s.name === state.selected;
        return el(
          "tr",
          {
            class: `cursor-pointer border-t border-default hover:bg-nav-hover ${selected ? "bg-nav-hover" : ""}`,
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
            el("td", { class: "px-3 py-1.5 text-heading" }, [
              s.display_name,
              s.critical ? el("span", { class: "ml-2" }, createBadge("Protected")) : null,
            ]),
            el("td", { class: "px-3 py-1.5", text: stateLabel(s.state) }),
            el("td", { class: "px-3 py-1.5", text: startTypeLabel(s.start_type) }),
            el("td", { class: "px-3 py-1.5 text-right", text: s.pid ? String(s.pid) : "-" }),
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
    const typeSelect = el(
      "select",
      { "aria-label": "Start type", class: "px-3 py-2 rounded-md border border-control bg-page text-heading", disabled: disabled(can.change) },
      SETTABLE_START_TYPES.map((type) => el("option", { value: type, text: startTypeLabel(type), selected: type === s.start_type })),
    );
    const rows = [
      ["Name", s.name],
      ["Runs as", s.account ?? "-"],
      ["Program", s.binary_path ?? "-"],
    ];
    detail.replaceChildren(
      createCard({
        title: s.display_name,
        children: [
          el("p", { class: "m-0", text: s.description ?? "No description." }),
          el("dl", { class: "grid grid-cols-[max-content_1fr] gap-x-6 gap-y-1 m-0 text-caption" },
            rows.flatMap(([term, value]) => [el("dt", { class: "text-body-subtle", text: term }), el("dd", { class: "m-0 text-heading break-all", text: value })])),
          can.reason ? el("p", { class: "m-0 text-caption text-body-subtle", text: can.reason }) : null,
          el("div", { class: "flex flex-wrap items-center gap-2" }, [
            createButton({ label: "Start", variant: "secondary", disabled: disabled(can.start), onClick: () => act(s, "start") }),
            createButton({ label: "Stop", variant: "secondary", disabled: disabled(can.stop), onClick: () => act(s, "stop") }),
            createButton({ label: "Restart", variant: "secondary", disabled: disabled(can.restart), onClick: () => act(s, "restart") }),
            el("span", { class: "ml-2 text-body-subtle", text: "Start type" }),
            typeSelect,
            createButton({
              label: "Apply",
              disabled: disabled(can.change),
              onClick: () => changeType(s, typeSelect.value),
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
      confirmLabel: "Change",
      destructive: startType === "disabled",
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

  const head = ["Name", "Status", "Start type", "PID"].map((label, i) =>
    el("th", { scope: "col", class: `sticky top-0 px-3 py-2 bg-tint font-normal ${i === 3 ? "text-right" : "text-left"}`, text: label }),
  );
  root.append(
    el("div", { class: "flex flex-wrap items-center gap-3" }, [search, filter, refreshButton]),
    summary,
    el("div", { class: "max-h-[40vh] overflow-auto border border-default rounded-md" },
      el("table", { class: "w-full text-cell border-collapse" }, [el("thead", {}, el("tr", {}, head)), body])),
    detail,
    el("p", { class: "m-0 text-caption text-body-subtle" },
      "Starting, stopping and changing services needs administrator rights. If Windows refuses, start fluxCare as administrator."),
  );
  render();
  return root;
}
