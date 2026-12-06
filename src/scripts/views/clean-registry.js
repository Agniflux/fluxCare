import { confirmDialog, createBadge, createButton, createCard, createCheckbox, createNotice, el, emptyState, formDialog, icon, infoCaption, riskBadge, stepList, toast } from "../components.js";
import { riskLabel, triState } from "../clean-model.js";
import { cleanRegistry, listRegistryBackups, restoreRegistryBackup, scanRegistry } from "../ipc.js";
import {
  REGISTRY_CONFIRM_WORD,
  countText,
  defaultRegistrySelection,
  groupChecks,
  groupItems,
  keyText,
  readyChecks,
  resultText,
  typedConfirmMatches,
} from "../registry-model.js";

// Registry tab of the Clean page. Analyze reads the registry for the ticked
// checks and lists every key it would change; Clean removes the ticked entries
// after a typed confirmation and a .reg backup; the Backups card restores.
// Checks without a backend yet are shown but cannot be ticked.

const ICON_BUTTON =
  "inline-flex items-center justify-center size-8 shrink-0 rounded-md text-heading cursor-pointer hover:bg-nav-hover";

const STEPS = [
  "Tick what to check. Every check starts off.",
  "Choose Analyze. fluxCare only reads the registry and lists each key it would change, with the reason.",
  "Review every key and its value. Untick any you want to keep.",
  "Before any change, fluxCare saves a backup of those keys (.reg file) on this PC.",
  `Confirm by typing ${REGISTRY_CONFIRM_WORD}. Entries in system-wide places need fluxCare to run as administrator.`,
  "Undo at any time: each backup is listed below with a Restore button.",
];

/** Builds the Registry panel and its action bar. State lives for the page's lifetime. */
export function createRegistryPanel() {
  const state = {
    selected: defaultRegistrySelection(),
    open: new Set(["Programs"]),
    items: null,
    picked: new Set(),
    elevated: false,
    busy: false,
    backups: [],
  };
  const readyIds = readyChecks().map((c) => c.id);
  const side = el("div", { class: "flex flex-col gap-4 min-w-0" });
  const tree = el("div", { class: "flex flex-col" });
  const summary = el("p", { class: "m-0 text-heading" });
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const analyzeButton = createButton({ label: "Analyze", variant: "secondary", iconName: "search", onClick: () => analyze() });
  const cleanButton = createButton({ label: "Clean", variant: "primary", iconName: "brush-cleaning", disabled: true, onClick: () => clean() });

  function setMany(ids, checked) {
    for (const id of ids) {
      if (checked) state.selected.add(id);
      else state.selected.delete(id);
    }
    render();
  }

  function render() {
    const allIds = readyIds;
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
      const ids = group.checks.filter((c) => c.ready).map((c) => c.id);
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
              disabled: !check.ready || state.busy,
              checked: state.selected.has(check.id),
              onChange: (checked) => setMany([check.id], checked),
            });
            return el("li", { class: "flex flex-col gap-1 pl-10 pr-4 py-2" }, [
              el("div", { class: "flex flex-wrap items-center gap-2" }, [
                cb.element,
                check.risk === "low" ? null : riskBadge(riskLabel(check.risk)),
                check.ready ? null : createBadge("Not available yet"),
              ]),
              el("p", { class: "m-0 pl-6 text-caption text-body-subtle", text: check.description }),
            ]);
          }),
        ),
      );
    }
    tree.replaceChildren(...rows);
    renderBar();
  }

  function renderBar() {
    summary.textContent = state.items
      ? `${state.picked.size} of ${state.items.length} found selected for removal`
      : `${state.selected.size} of ${readyIds.length} selected`;
    analyzeButton.disabled = state.busy || state.selected.size === 0;
    cleanButton.disabled = state.busy || state.picked.size === 0;
  }

  async function analyze() {
    state.busy = true;
    status.textContent = "Analyzing. Nothing is changed.";
    render();
    try {
      const scanned = await scanRegistry([...state.selected]);
      state.items = scanned.items;
      state.elevated = scanned.elevated;
      state.picked = new Set(scanned.items.filter((i) => !i.needs_admin || scanned.elevated).map((i) => i.id));
      status.textContent = scanned.items.length === 0 ? "Nothing found." : "";
    } catch (error) {
      status.textContent = "";
      toast(error?.message ?? "The analysis failed.", "error");
    }
    state.busy = false;
    render();
    renderSide();
  }

  async function clean() {
    const ids = [...state.picked];
    if (ids.length === 0) return;
    const input = el("input", {
      type: "text",
      class: "w-full px-3 py-2 border border-default rounded-md bg-page text-heading",
      "aria-label": `Type ${REGISTRY_CONFIRM_WORD} to confirm`,
      autocomplete: "off",
    });
    const ok = await formDialog({
      title: "Remove registry entries?",
      content: el("div", { class: "flex flex-col gap-2" }, [
        el("p", { class: "m-0 text-body-subtle", text: `${countText(ids.length)} will be removed from the registry. fluxCare saves a backup of each key first, and you can restore it from the Backups list.` }),
        el("label", { class: "text-caption text-body-subtle", text: `Type ${REGISTRY_CONFIRM_WORD} to confirm` }),
        input,
      ]),
      confirmLabel: "Remove",
      isValid: () => {
        if (typedConfirmMatches(input.value)) return true;
        toast(`Type ${REGISTRY_CONFIRM_WORD} to confirm.`, "error");
        return false;
      },
    });
    if (!ok) return;
    state.busy = true;
    status.textContent = "Saving backups and removing.";
    render();
    try {
      const result = await cleanRegistry(ids, input.value);
      toast(resultText(result), result.failed.length > 0 ? "info" : "success");
    } catch (error) {
      toast(error?.message ?? "The entries could not be removed.", "error");
    }
    state.busy = false;
    await loadBackups();
    await analyze();
  }

  async function restore(backup) {
    const ok = await confirmDialog({
      title: "Restore this backup?",
      message: `This puts back ${countText(backup.items)} saved on ${formatWhen(backup.id)}. Nothing is removed. Restoring into system-wide places needs administrator rights.`,
      confirmLabel: "Restore",
    });
    if (!ok) return;
    try {
      await restoreRegistryBackup(backup.id);
      toast("The backup was restored.", "success");
    } catch (error) {
      toast(error?.message ?? "The backup could not be restored.", "error");
    }
  }

  async function loadBackups() {
    try {
      state.backups = await listRegistryBackups();
    } catch {
      state.backups = [];
    }
    renderSide();
  }

  function formatWhen(unixText) {
    const n = Number(unixText);
    return Number.isFinite(n) ? new Date(n * 1000).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" }) : unixText;
  }

  function resultsCard() {
    if (state.items.length === 0) {
      return emptyState({ iconName: "check", title: "Nothing found", message: "None of the ticked checks found an entry that points at a missing file." });
    }
    const groups = groupItems(state.items).map(({ check, items }) => {
      const ids = items.map((i) => i.id);
      const allPicked = ids.every((id) => state.picked.has(id));
      const somePicked = ids.some((id) => state.picked.has(id));
      const head = createCheckbox({
        label: `${check.name} (${items.length})`,
        checked: allPicked,
        indeterminate: !allPicked && somePicked,
        onChange: (on) => {
          for (const id of ids) (on ? state.picked.add(id) : state.picked.delete(id));
          renderSide();
          renderBar();
        },
      });
      const rows = items.map((item) =>
        el("li", { class: "flex items-start gap-3 px-3 py-2 border-t border-default" }, [
          createCheckbox({
            checked: state.picked.has(item.id),
            disabled: item.needs_admin && !state.elevated,
            onChange: (on) => {
              if (on) state.picked.add(item.id);
              else state.picked.delete(item.id);
              renderSide();
              renderBar();
            },
          }).element,
          el("div", { class: "flex flex-col min-w-0" }, [
            el("span", { class: "text-heading break-all", text: item.name }),
            el("span", { class: "text-caption text-body-subtle break-all", text: keyText(item) }),
            el("span", { class: "text-caption text-body-subtle break-all", text: `Missing: ${item.missing}` }),
            item.needs_admin && !state.elevated ? el("span", { class: "text-caption text-body-subtle", text: "Needs administrator rights to remove." }) : null,
          ]),
        ]),
      );
      return el("div", { class: "flex flex-col gap-2" }, [
        head.element,
        el("ul", { class: "m-0 p-0 list-none border border-default rounded-md bg-page max-h-[40vh] overflow-auto" }, rows),
      ]);
    });
    return createCard({ title: `${countText(state.items.length)} found`, children: groups });
  }

  function backupsCard() {
    if (state.backups.length === 0) {
      return createCard({
        title: "Backups",
        children: emptyState({
          iconName: "database",
          title: "No registry backups yet",
          message: "Every registry change is saved here first, with the date, what changed and a Restore button.",
        }),
      });
    }
    return createCard({
      title: "Backups",
      children: state.backups.map((b) =>
        el("div", { class: "flex items-center justify-between gap-4 py-2 border-t border-default first:border-t-0" }, [
          el("div", { class: "flex flex-col min-w-0" }, [
            el("span", { class: "text-heading", text: `${formatWhen(b.id)} · ${countText(b.items)}` }),
            el("span", { class: "text-caption text-body-subtle truncate", text: b.names.join(", ") }),
          ]),
          createButton({ label: "Restore", variant: "secondary", iconName: "rotate-ccw", onClick: () => restore(b) }),
        ]),
      ),
    });
  }

  function renderSide() {
    side.replaceChildren(state.items ? resultsCard() : explainer, backupsCard());
  }

  const explainer = createCard({
    title: "How registry cleaning works",
    children: [
      stepList(STEPS),
      infoCaption("fluxCare never runs registry cleaning on its own or on a schedule."),
    ],
  });

  const notice = createNotice({
    title: "A backup of every key is saved before any change, and you can restore it.",
    message: "These checks look for entries that point to apps and files no longer on this PC. Removing them tidies the registry; it does not make Windows faster.",
  });

  const panel = el("div", { class: "flex flex-col gap-4" }, [
    notice,
    el("div", { class: "grid grid-cols-1 min-[960px]:grid-cols-[280px_minmax(0,1fr)] min-[1440px]:grid-cols-[320px_minmax(0,1fr)] gap-4 items-start" }, [
      el("section", { class: "flex flex-col bg-tint border border-default rounded-md overflow-hidden", "aria-label": "Registry checks" }, tree),
      side,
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
  renderSide();
  loadBackups();
  return { panel, actionBar };
}
