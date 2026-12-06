import { createButton, createCard, createCheckbox, createNotice, el, emptyState, icon, infoCaption, riskBadge, stepList } from "../components.js";
import { riskLabel, triState } from "../clean-model.js";
import { REGISTRY_CHECKS, REGISTRY_CONFIRM_WORD, defaultRegistrySelection, groupChecks } from "../registry-model.js";

// Registry tab of the Clean page. The registry backend arrives in Phase 8.5, so
// this panel shows what will be checked and how it will work, with no results
// and no sample data. Analyze stays disabled and says why.

const ICON_BUTTON =
  "inline-flex items-center justify-center size-8 shrink-0 rounded-md text-heading cursor-pointer hover:bg-nav-hover";

const STEPS = [
  "Tick what to check. Every check starts off.",
  "Choose Analyze. fluxCare only reads the registry and lists each key it would change, with the reason.",
  "Review every key and its value. Untick any you want to keep.",
  "Before any change, fluxCare saves a backup of those keys (.reg file) on this PC.",
  `Confirm by typing ${REGISTRY_CONFIRM_WORD}. Windows then asks for administrator rights for this tool only.`,
  "Undo at any time: each backup is listed below with a Restore button.",
];

/** Builds the Registry panel and its action bar. State lives for the page's lifetime. */
export function createRegistryPanel() {
  const state = { selected: defaultRegistrySelection(), open: new Set(["Programs"]) };
  const tree = el("div", { class: "flex flex-col" });
  const summary = el("p", { class: "m-0 text-heading" });
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const analyzeButton = createButton({ label: "Analyze", variant: "secondary", iconName: "search", disabled: true });
  const cleanButton = createButton({ label: "Clean", variant: "primary", iconName: "brush-cleaning", disabled: true });

  function setMany(ids, checked) {
    for (const id of ids) {
      if (checked) state.selected.add(id);
      else state.selected.delete(id);
    }
    render();
  }

  function render() {
    const allIds = REGISTRY_CHECKS.map((c) => c.id);
    const allTri = triState(allIds, state.selected);
    const all = createCheckbox({
      label: "Select all",
      checked: allTri === "all",
      indeterminate: allTri === "some",
      onChange: (checked) => setMany(allIds, checked),
    });
    const rows = [
      el("div", { class: "flex items-center gap-2 px-4 py-3 border-b border-default" }, [
        all.element,
        el("span", { class: "ml-auto text-caption text-body-subtle", text: `${state.selected.size} of ${allIds.length} selected` }),
      ]),
    ];
    for (const group of groupChecks()) {
      const ids = group.checks.map((c) => c.id);
      const tri = triState(ids, state.selected);
      const open = state.open.has(group.area);
      const panelId = `registry-area-${group.area.replace(/[^A-Za-z0-9]/g, "-")}`;
      const box = createCheckbox({
        label: group.area,
        checked: tri === "all",
        indeterminate: tri === "some",
        onChange: (checked) => setMany(ids, checked),
      });
      const chevron = icon(open ? "chevron-up" : "chevron-down");
      chevron.classList.add("size-4");
      rows.push(
        el("div", { class: "flex items-center gap-2 px-4 py-2 border-b border-default" }, [
          box.element,
          el("span", { class: "ml-auto text-caption text-body-subtle", text: `${ids.filter((id) => state.selected.has(id)).length} of ${ids.length}` }),
          el(
            "button",
            {
              type: "button",
              class: ICON_BUTTON,
              "aria-expanded": String(open),
              "aria-controls": panelId,
              "aria-label": `${open ? "Hide" : "Show"} ${group.area} checks`,
              onClick: () => {
                if (open) state.open.delete(group.area);
                else state.open.add(group.area);
                render();
              },
            },
            chevron,
          ),
        ]),
      );
      if (!open) continue;
      rows.push(
        el(
          "ul",
          { id: panelId, class: "m-0 p-0 list-none flex flex-col border-b border-default bg-page" },
          group.checks.map((check) => {
            const cb = createCheckbox({
              label: check.name,
              checked: state.selected.has(check.id),
              onChange: (checked) => setMany([check.id], checked),
            });
            return el("li", { class: "flex flex-col gap-1 pl-10 pr-4 py-2" }, [
              el("div", { class: "flex flex-wrap items-center gap-2" }, [
                cb.element,
                check.risk === "low" ? null : riskBadge(riskLabel(check.risk)),
              ]),
              el("p", { class: "m-0 pl-6 text-caption text-body-subtle", text: check.description }),
            ]);
          }),
        ),
      );
    }
    tree.replaceChildren(...rows);
    summary.textContent = `${state.selected.size} of ${allIds.length} selected`;
    status.textContent = "Registry analysis is not available yet. It is planned for Phase 8.5.";
  }

  const explainer = createCard({
    title: "How registry cleaning will work",
    children: [
      stepList(STEPS),
      infoCaption("fluxCare never runs registry cleaning on its own or on a schedule."),
    ],
  });

  const backups = createCard({
    title: "Backups",
    children: emptyState({
      iconName: "database",
      title: "No registry backups yet",
      message: "Every registry change will be saved here first, with the date, what changed and a Restore button.",
    }),
  });

  const notice = createNotice({
    title: "A backup of every key is saved before any change, and you can restore it.",
    message: "These checks look for entries that point to apps and files no longer on this PC. Removing them tidies the registry; it does not make Windows faster.",
  });

  const panel = el("div", { class: "flex flex-col gap-4" }, [
    notice,
    el("div", { class: "grid grid-cols-1 min-[960px]:grid-cols-[280px_minmax(0,1fr)] min-[1440px]:grid-cols-[320px_minmax(0,1fr)] gap-4 items-start" }, [
      el("section", { class: "flex flex-col bg-tint border border-default rounded-md overflow-hidden", "aria-label": "Registry checks" }, tree),
      el("div", { class: "flex flex-col gap-4 min-w-0" }, [explainer, backups]),
    ]),
  ]);

  const actionBar = el(
    "div",
    { class: "sticky -bottom-6 min-[960px]:-bottom-8 z-10 -mx-6 -mb-6 min-[960px]:-mx-8 min-[960px]:-mb-8 mt-auto px-6 min-[960px]:px-8 py-3 bg-page border-t border-default" },
    el("div", { class: "flex flex-wrap items-center justify-end gap-x-4 gap-y-2 max-w-[1200px] min-[1440px]:max-w-[1400px] min-[1920px]:max-w-[1600px]" }, [
      el("div", { class: "mr-auto flex flex-col" }, [summary, status]),
      analyzeButton,
      cleanButton,
    ]),
  );

  render();
  return { panel, actionBar };
}
