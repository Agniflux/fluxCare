import {
  DEFAULT_SORT,
  cleanSummary,
  cleanableIds,
  confirmMessage,
  countText,
  defaultSelection,
  groupByCategory,
  needsAnalysis,
  nextSort,
  resultGroups,
  resultNotes,
  resultText,
  riskLabel,
  selectedText,
  selectionTotals,
  tabSummary,
  triState,
} from "../clean-model.js";
import {
  confirmDialog,
  createBadge,
  createButton,
  createCard,
  createCheckbox,
  createMeter,
  createRadio,
  el,
  emptyState,
  icon,
  infoCaption,
  pageHeader,
  riskBadge,
  sortHeader,
  stepList,
  toast,
} from "../components.js";
import { formatBytes } from "../format.js";
import { createRegistryPanel } from "./clean-registry.js";
import { cancelScan, cleanRules, getCleanHistory, listRules, onProgress, scanRules } from "../ipc.js";

// Clean page layout (fluxCare's own): source tabs on top; a "What to check"
// tree on the left; on the right an explainer, live progress, or the results
// table; and an action bar that stays in view at the bottom.

const MODE_TEXT = {
  recycle: "Move to the Recycle Bin (recommended)",
  permanent: "Delete permanently (cannot be undone)",
};

const SOURCES = [
  { id: "files", label: "Files", iconName: "files" },
  { id: "registry", label: "Registry", iconName: "database" },
];

const COLUMNS = [
  { key: "name", label: "Name", align: "left" },
  { key: "count", label: "Items", align: "right", width: "w-24" },
  { key: "size", label: "Size", align: "right", width: "w-28" },
];

const STEPS = [
  "Tick what to check on the left. Items that need more care show their risk.",
  "Choose Analyze. fluxCare lists what it finds and changes nothing.",
  "Review each item with its path and size. Untick anything you want to keep.",
  "Choose Clean and confirm. Items go to the Recycle Bin unless you choose otherwise.",
];

const ICON_BUTTON =
  "inline-flex items-center justify-center size-8 shrink-0 rounded-md text-heading cursor-pointer hover:bg-nav-hover disabled:opacity-55 disabled:cursor-not-allowed";

function formatTime(unixSeconds) {
  return new Date(unixSeconds * 1000).toLocaleString();
}

function sizeText(row) {
  if (row.result.status !== "scanned") return "";
  return `${formatBytes(row.bytes)}${row.result.limit_reached ? "+" : ""}`;
}

function itemList(items, truncated, total) {
  const list = el("ul", { class: "m-0 p-0 list-none flex flex-col gap-1 max-h-64 overflow-y-auto text-caption" });
  for (const item of items) {
    list.append(
      el("li", { class: "flex gap-3" }, [
        el("span", { class: "w-16 shrink-0 text-right text-heading", text: formatBytes(item.size_bytes) }),
        el("span", { class: "break-all", text: item.path }),
      ]),
    );
  }
  if (truncated) {
    list.append(el("li", { class: "pl-[76px] text-body-subtle", text: `Showing the largest ${items.length} of ${total.toLocaleString("en-US")}.` }));
  }
  return list;
}

function noteLine(text) {
  const symbol = icon("info");
  symbol.classList.add("size-4", "shrink-0", "mt-px", "text-fg-brand");
  return el("p", { class: "m-0 flex items-start gap-2 text-caption text-heading" }, [symbol, text]);
}

/** Replaces a button's leading icon. */
function swapIcon(button, name) {
  const old = button.querySelector(".icon");
  if (old) old.replaceWith(icon(name));
}

function chevron(open) {
  const node = icon(open ? "chevron-up" : "chevron-down");
  node.classList.add("size-4");
  return node;
}

export async function renderClean() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1200px] min-[1440px]:max-w-[1400px] min-[1920px]:max-w-[1600px] min-h-full [&>header]:mb-2" }, [
    pageHeader("Clean", "Find temporary files and caches, review exactly what is found, then remove only what you approve."),
  ]);

  let rules;
  try {
    // Browser data lives on the Privacy page.
    rules = (await listRules()).filter((r) => r.category !== "Browsers");
  } catch (error) {
    root.append(createCard({ title: "Clean", children: el("p", { text: error?.message ?? "The cleaning rules could not be loaded." }) }));
    return root;
  }
  if (rules.length === 0) {
    root.append(emptyState({ iconName: "brush-cleaning", title: "No cleaning rules", message: "The built-in rules could not be found." }));
    return root;
  }

  const state = {
    rules,
    selected: defaultSelection(rules),
    report: null,
    mode: "recycle",
    busy: null, // "scan" | "clean" | null
    source: "files",
    openCategories: new Set(), // expanded in the left tree
    openGroups: new Set(), // expanded in the results table (all open after each analysis)
    openRows: new Set(), // rule rows showing their paths
    sort: { ...DEFAULT_SORT },
    runIds: [], // rules in the current analysis or clean, in order, for "Rule 2 of 4"
  };

  // Pieces that persist between renders.
  const sourceTabs = el("div", { class: "flex flex-wrap gap-1 border-b border-default", role: "tablist", "aria-label": "What to clean" });
  const sourcePanel = el("div", { id: "clean-source-panel", role: "tabpanel" });
  const tree = el("div", { class: "flex flex-col" });
  const results = el("div", { class: "flex flex-col gap-3 min-w-0" });
  const outcome = el("div", { class: "flex flex-col gap-4" });
  const history = el("div");

  const meter = createMeter({ label: "Working", percent: null, text: "" });
  const meterNote = el("p", { class: "m-0 text-caption text-body-subtle" });
  const stopButton = createButton({ label: "Stop", variant: "secondary", iconName: "circle-stop", onClick: () => cancelScan().catch(() => {}) });
  const analyzeButton = createButton({ label: "Analyze", variant: "secondary", iconName: "search", onClick: () => analyze() });
  const cleanButton = createButton({ label: "Clean", variant: "primary", iconName: "brush-cleaning", onClick: () => clean() });
  const summary = el("p", { class: "m-0 text-heading" });
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });

  // Stacked radios under a divider, as in the "How cleaning works" card.
  const modeBox = el("fieldset", { class: "flex flex-col gap-2 m-0 mt-1 p-0 pt-3 border-0 border-t border-default [&>label]:min-h-8" }, [
    el("legend", { class: "float-left p-0 mb-1 text-heading", text: "When cleaning" }),
    ...["recycle", "permanent"].map((value) =>
      createRadio({
        name: "clean-mode",
        value,
        label: MODE_TEXT[value],
        checked: state.mode === value,
        onChange: (v) => {
          state.mode = v;
        },
      }),
    ),
  ]);

  // Flowbite sticky bottom bar: the selection total on the left, actions on the right.
  // Sticky offsets stop at the page padding, so the bar is pulled into it (-bottom-6 / -mb-6, -8 from 960 px up)
  // and sits on the window edge with nothing scrolling underneath.
  const actionBar = el(
    "div",
    { class: "sticky -bottom-6 min-[960px]:-bottom-8 z-10 -mx-6 -mb-6 min-[960px]:-mx-8 min-[960px]:-mb-8 mt-auto px-6 min-[960px]:px-8 py-3 bg-page border-t border-default" },
    el("div", { class: "flex flex-wrap items-center justify-end gap-x-4 gap-y-2 max-w-[1200px] min-[1440px]:max-w-[1400px] min-[1920px]:max-w-[1600px]" }, [
      el("div", { class: "mr-auto flex flex-col" }, [summary, status]),
      analyzeButton,
      cleanButton,
    ]),
  );

  // Registry tab: checks, how it works and backups. Built once so ticks survive tab switches.
  const registry = createRegistryPanel();

  // ---- Rendering -------------------------------------------------------

  function render() {
    renderSourceTabs();
    renderSourcePanel();
    refreshControls();
  }

  function renderSourceTabs() {
    sourceTabs.replaceChildren();
    SOURCES.forEach((source, index) => {
      const active = source.id === state.source;
      const select = (id) => {
        state.source = id;
        render();
        document.getElementById(`clean-source-${id}`)?.focus();
      };
      sourceTabs.append(
        el(
          "button",
          {
            type: "button",
            role: "tab",
            id: `clean-source-${source.id}`,
            "aria-selected": String(active),
            "aria-controls": "clean-source-panel",
            tabindex: active ? "0" : "-1",
            class:
              "flex items-center gap-2 min-h-10 px-4 py-2 -mb-px border-b-2 border-transparent text-heading cursor-pointer hover:bg-nav-hover aria-selected:border-brand aria-selected:text-fg-brand",
            onClick: () => select(source.id),
            onKeydown: (event) => {
              const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
              if (step === 0) return;
              event.preventDefault();
              select(SOURCES[(index + step + SOURCES.length) % SOURCES.length].id);
            },
          },
          [icon(source.iconName), source.label],
        ),
      );
    });
  }

  function renderSourcePanel() {
    sourcePanel.setAttribute("aria-labelledby", `clean-source-${state.source}`);
    actionBar.classList.toggle("hidden", state.source !== "files");
    registry.actionBar.classList.toggle("hidden", state.source !== "registry");
    if (state.source === "registry") {
      sourcePanel.replaceChildren(registry.panel);
      return;
    }
    renderTree();
    renderResults();
    sourcePanel.replaceChildren(
      el("div", { class: "grid grid-cols-1 min-[960px]:grid-cols-[280px_minmax(0,1fr)] min-[1440px]:grid-cols-[320px_minmax(0,1fr)] gap-4 items-start" }, [
        el("section", { class: "flex flex-col bg-tint border border-default rounded-md overflow-hidden", "aria-label": "What to check" }, tree),
        results,
      ]),
    );
  }

  // Left: what to check. Category rows are tri-state and expand to their rules.
  function renderTree() {
    const busy = state.busy !== null;
    const allIds = state.rules.map((r) => r.id);
    const allTri = triState(allIds, state.selected);
    const all = createCheckbox({
      label: "Select all",
      checked: allTri === "all",
      indeterminate: allTri === "some",
      disabled: busy,
      onChange: (checked) => {
        for (const id of allIds) {
          if (checked) state.selected.add(id);
          else state.selected.delete(id);
        }
        render();
      },
    });
    const rows = [
      el("div", { class: "flex items-center gap-2 px-4 py-3 border-b border-default" }, [
        all.element,
        el("span", { class: "ml-auto text-caption text-body-subtle", text: selectedText(state.rules, state.selected) }),
      ]),
    ];

    for (const group of groupByCategory(state.rules)) {
      const ids = group.rules.map((r) => r.id);
      const tri = triState(ids, state.selected);
      const open = state.openCategories.has(group.category);
      const sum = tabSummary(group.rules, state.selected, state.report);
      const box = createCheckbox({
        label: group.category,
        checked: tri === "all",
        indeterminate: tri === "some",
        disabled: busy,
        onChange: (checked) => {
          for (const id of ids) {
            if (checked) state.selected.add(id);
            else state.selected.delete(id);
          }
          render();
        },
      });
      const panelId = `clean-cat-${group.category.replace(/[^A-Za-z0-9]/g, "-")}`;
      rows.push(
        el("div", { class: "flex items-center gap-2 px-4 py-2 border-b border-default" }, [
          box.element,
          el("span", { class: "ml-auto text-caption text-body-subtle", text: `${sum.selected} of ${sum.total}` }),
          el(
            "button",
            {
              type: "button",
              class: ICON_BUTTON,
              "aria-expanded": String(open),
              "aria-controls": panelId,
              "aria-label": `${open ? "Hide" : "Show"} ${group.category} items`,
              onClick: () => {
                if (open) state.openCategories.delete(group.category);
                else state.openCategories.add(group.category);
                renderSourcePanel();
              },
            },
            chevron(open),
          ),
        ]),
      );
      if (open) {
        rows.push(
          el(
            "ul",
            { id: panelId, class: "m-0 p-0 list-none flex flex-col border-b border-default bg-page" },
            group.rules.map((rule) => {
              const cb = createCheckbox({
                label: rule.name,
                checked: state.selected.has(rule.id),
                disabled: busy,
                onChange: (checked) => toggleRule(rule.id, checked),
              });
              return el("li", { class: "flex flex-col gap-1 pl-10 pr-4 py-2" }, [
                el("div", { class: "flex flex-wrap items-center gap-2" }, [
                  cb.element,
                  rule.risk === "low" ? null : riskBadge(riskLabel(rule.risk)),
                ]),
                el("p", { class: "m-0 pl-6 text-caption text-body-subtle", text: rule.description }),
              ]);
            }),
          ),
        );
      }
    }
    tree.replaceChildren(...rows);
  }

  function toggleRule(id, checked) {
    if (checked) state.selected.add(id);
    else state.selected.delete(id);
    render();
  }

  // Right: explainer, progress, or results.
  function renderResults() {
    if (state.busy !== null) {
      results.replaceChildren(
        createCard({
          title: state.busy === "scan" ? "Analyzing" : "Cleaning",
          children: [meter.element, meterNote, el("div", { class: "self-start" }, stopButton)],
        }),
      );
      stopButton.disabled = false;
      return;
    }
    if (!state.report) {
      results.replaceChildren(
        createCard({
          title: "How cleaning works",
          children: [stepList(STEPS), modeBox],
        }),
        outcome,
        history,
      );
      return;
    }
    results.replaceChildren(resultsCard(), outcome, history);
  }

  function headerCell(column) {
    return sortHeader({
      label: column.label,
      align: column.align,
      active: state.sort.key === column.key,
      dir: state.sort.dir,
      extraClass: column.width ?? "",
      onClick: () => {
        state.sort = nextSort(state.sort, column.key);
        renderResults();
      },
    });
  }

  function resultsCard() {
    const report = state.report;
    const groups = resultGroups(state.rules, report, state.selected, state.sort);
    const body = el("tbody");
    for (const group of groups) {
      const open = state.openGroups.has(group.category);
      body.append(
        el("tr", { class: "h-9 border-t border-default bg-tint" }, [
          el("th", { scope: "rowgroup", class: "px-3 py-1.5 text-left font-normal" }, [
            el(
              "button",
              {
                type: "button",
                class: "inline-flex items-center gap-2 text-heading cursor-pointer",
                "aria-expanded": String(open),
                onClick: () => {
                  if (open) state.openGroups.delete(group.category);
                  else state.openGroups.add(group.category);
                  renderResults();
                },
              },
              [chevron(open), group.category],
            ),
          ]),
          el("td", { class: "px-3 py-1.5 text-right text-heading whitespace-nowrap", text: group.count.toLocaleString("en-US") }),
          el("td", { class: "px-3 py-1.5 text-right text-heading whitespace-nowrap", text: formatBytes(group.bytes) }),
        ]),
      );
      if (!open) continue;
      for (const row of group.rows) body.append(...ruleRows(row));
    }

    const table = el("table", { class: "w-full border-collapse text-cell" }, [
      el("caption", { class: "sr-only", text: "Analysis results. Totals count ticked items only." }),
      el("thead", {}, el("tr", { class: "h-9" }, COLUMNS.map(headerCell))),
      body,
    ]);

    return createCard({
      children: [
        el("div", { class: "flex flex-wrap items-center gap-2" }, [
          el("h2", { class: "text-section", text: "Analysis results" }),
          report.cancelled ? createBadge("Incomplete", "info") : null,
          el("span", { class: "ml-auto text-caption text-body-subtle", text: "Nothing has been removed yet." }),
        ]),
        el("div", { class: "overflow-x-auto bg-page border border-default rounded-md" }, table),
        modeBox,
      ],
    });
  }

  function ruleRows(row) {
    const { rule, result } = row;
    const open = state.openRows.has(rule.id);
    const notes = resultNotes(result);
    const hasItems = result.items?.length > 0;
    const expandable = hasItems || notes.length > 0;
    const scanned = result.status === "scanned";
    const cb = createCheckbox({
      label: rule.name,
      checked: state.selected.has(rule.id),
      disabled: state.busy !== null,
      onChange: (checked) => toggleRule(rule.id, checked),
    });
    const detailsId = `clean-row-${rule.id.replace(/[^A-Za-z0-9]/g, "-")}`;
    const rows = [
      el("tr", { class: "h-9 border-t border-default" }, [
        el("td", { class: "pl-9 pr-1 py-1" }, [
          el("div", { class: "flex flex-wrap items-center gap-x-2 gap-y-1" }, [
            cb.element,
            rule.risk === "low" ? null : riskBadge(riskLabel(rule.risk)),
            scanned && row.count > 0 ? null : el("span", { class: "text-caption text-body-subtle", text: resultText(result) }),
            notes.length > 0 ? createBadge(`${notes.length} ${notes.length === 1 ? "note" : "notes"}`, "info", "info") : null,
            expandable
              ? el(
                  "button",
                  {
                    type: "button",
                    class: `${ICON_BUTTON} ml-auto`,
                    "aria-expanded": String(open),
                    "aria-controls": detailsId,
                    "aria-label": `${open ? "Hide" : "Show"} what was found for ${rule.name}`,
                    onClick: () => {
                      if (open) state.openRows.delete(rule.id);
                      else state.openRows.add(rule.id);
                      renderResults();
                    },
                  },
                  chevron(open),
                )
              : null,
          ]),
        ]),
        el("td", { class: "px-3 py-1.5 text-right whitespace-nowrap", text: scanned ? row.count.toLocaleString("en-US") : "" }),
        el("td", { class: "px-3 py-1.5 text-right whitespace-nowrap", text: sizeText(row) }),
      ]),
    ];
    if (open && expandable) {
      rows.push(
        el("tr", { id: detailsId }, [
          el("td", { colspan: "3", class: "pl-[60px] pr-3 pb-3" }, [
            el("div", { class: "flex flex-col gap-2" }, [
              ...notes.map((note) => noteLine(note)),
              hasItems ? itemList(result.items, result.items_truncated, result.item_count) : null,
            ]),
          ]),
        ]),
      );
    }
    return rows;
  }

  function refreshControls() {
    const busy = state.busy !== null;
    const totals = selectionTotals(state.report, state.selected);
    const stale = needsAnalysis(state.report, state.selected);
    const canClean = !busy && !stale && !state.report?.cancelled && cleanableIds(state.report, state.selected).length > 0;
    analyzeButton.disabled = busy || state.selected.size === 0;
    analyzeButton.lastChild.textContent = state.report ? "Analyze again" : "Analyze";
    swapIcon(analyzeButton, state.report ? "refresh-cw" : "search");
    cleanButton.disabled = !canClean;

    if (!state.report) summary.textContent = selectedText(state.rules, state.selected);
    else summary.textContent = `${formatBytes(totals.bytes)} (${countText(totals.count)}) selected`;

    if (busy) return;
    if (state.selected.size === 0) status.textContent = "Tick at least one item, then choose Analyze.";
    else if (!state.report) status.textContent = "Analyzing changes nothing on your PC.";
    else if (state.report.cancelled) status.textContent = "The analysis was stopped, so cleaning is off. Analyze again to finish.";
    else if (stale) status.textContent = "Your selection changed. Analyze again to include the new items.";
    else status.textContent = totals.count === 0 ? "Nothing to clean in the ticked items." : "Review the list, then choose Clean.";
  }

  // ---- Actions ---------------------------------------------------------

  function setBusy(kind) {
    state.busy = kind;
    render();
  }

  async function withProgress(task, work) {
    meter.update(null, "", "Starting...");
    meterNote.textContent = task === "scan" ? "Nothing on your PC is changed while analyzing." : "Only what you approved is removed.";
    const stop = await onProgress((p) => {
      if (p.task !== task) return;
      const percent = p.total > 0 ? (p.done / p.total) * 100 : null;
      const counts = p.total > 0 ? ` (${p.done.toLocaleString("en-US")} of ${p.total.toLocaleString("en-US")})` : "";
      meter.update(percent, percent == null ? "" : `${Math.round(percent)}%`, `${p.label}${counts}`);
      meterNote.textContent = progressNote(task, p.label);
      status.textContent = task === "scan" ? `Analyzing: ${p.label}` : `Cleaning: ${p.label}`;
    });
    try {
      return await work();
    } finally {
      stop();
    }
  }

  function progressNote(task, label) {
    const index = state.runIds.findIndex((id) => state.rules.find((r) => r.id === id)?.name === label);
    const step = index >= 0 ? `Rule ${index + 1} of ${state.runIds.length}. ` : "";
    return `${step}${task === "scan" ? "Nothing on your PC is changed while analyzing." : "Only what you approved is removed."}`;
  }

  async function analyze() {
    const ids = state.rules.filter((r) => state.selected.has(r.id)).map((r) => r.id);
    if (ids.length === 0) return;
    state.runIds = ids;
    outcome.replaceChildren();
    setBusy("scan");
    status.textContent = "Analyzing...";
    try {
      state.report = await withProgress("scan", () => scanRules(ids));
      state.openGroups = new Set(groupByCategory(state.rules).map((g) => g.category));
      state.openRows.clear();
      if (state.report.cancelled) toast("Analysis stopped. Results are incomplete, so cleaning is turned off.", "info");
    } catch (error) {
      state.report = null;
      toast(error?.message ?? "The analysis failed.", "error");
    }
    setBusy(null);
  }

  async function clean() {
    const ids = cleanableIds(state.report, state.selected);
    const totals = selectionTotals(state.report, state.selected);
    if (ids.length === 0 || state.report.cancelled) return;
    const ok = await confirmDialog({
      title: state.mode === "permanent" ? "Delete permanently?" : "Move to the Recycle Bin?",
      message: confirmMessage(totals, state.mode),
      confirmLabel: state.mode === "permanent" ? "Delete permanently" : "Move to Recycle Bin",
      destructive: true,
      confirmIcon: "trash-2",
    });
    if (!ok) return;
    state.runIds = ids;
    setBusy("clean");
    status.textContent = "Cleaning...";
    try {
      const report = await withProgress("clean", () => cleanRules(state.report.scan_id, ids, state.mode));
      // The preview is used up. Another clean needs a new analysis.
      state.report = null;
      showOutcome(report);
      toast(cleanSummary(report), report.failed_count > 0 ? "info" : "success");
    } catch (error) {
      toast(error?.message ?? "Cleaning failed.", "error");
      state.report = null;
    }
    setBusy(null);
    status.textContent = "Done. Analyze again to see what is left.";
    loadHistory();
  }

  // A disclosure button with a chevron, then "Reason: path" lines.
  function issueList(title, issues, total) {
    if (!issues.length) return null;
    const list = el(
      "ul",
      { class: "hidden m-0 p-0 pl-6 list-none flex-col gap-1 max-h-48 overflow-y-auto text-caption" },
      [
        ...issues.map((i) => el("li", { class: "break-all" }, [el("span", { class: "text-heading", text: `${i.reason}:` }), ` ${i.path}`])),
        total > issues.length ? el("li", { class: "text-body-subtle", text: `and ${(total - issues.length).toLocaleString("en-US")} more, listed in the clean log.` }) : null,
      ],
    );
    const arrowSlot = el("span", { class: "inline-flex" }, chevron(false));
    const toggle = el(
      "button",
      {
        type: "button",
        class: "self-start inline-flex items-center gap-2 min-h-8 text-fg-brand cursor-pointer",
        "aria-expanded": "false",
        onClick: () => {
          const open = toggle.getAttribute("aria-expanded") !== "true";
          toggle.setAttribute("aria-expanded", String(open));
          list.classList.toggle("hidden", !open);
          list.classList.toggle("flex", open);
          arrowSlot.replaceChildren(chevron(open));
        },
      },
      [arrowSlot, `${title} (${countText(total)})`],
    );
    return el("div", { class: "flex flex-col gap-2" }, [toggle, list]);
  }

  function showOutcome(report) {
    const changed = report.rules.filter((r) => r.removed_count + r.skipped_count + r.failed_count + r.already_gone_count > 0);
    const perRule = el(
      "div",
      { class: "flex flex-col border-t border-default text-cell" },
      changed.map((r) =>
        el("div", { class: "flex justify-between gap-3 py-1.5 border-b border-default last:border-b-0" }, [
          el("span", { class: "text-heading", text: r.name }),
          el("span", { class: "whitespace-nowrap", text: `${countText(r.removed_count)}, ${formatBytes(r.removed_bytes)}` }),
        ]),
      ),
    );
    const skipped = changed.flatMap((r) => r.skipped);
    const failed = changed.flatMap((r) => r.failed);
    const skippedTotal = changed.reduce((n, r) => n + r.skipped_count, 0);
    const failedTotal = changed.reduce((n, r) => n + r.failed_count, 0);
    outcome.replaceChildren(
      createCard({
        title: "Result",
        children: [
          el("div", { class: "flex flex-col gap-1" }, [
            el("p", { class: "m-0 text-heading", text: cleanSummary(report) }),
            report.mode === "recycle" ? el("p", { class: "m-0 text-caption text-body-subtle", text: "Space is freed when you empty the Recycle Bin." }) : null,
          ]),
          changed.length ? perRule : null,
          issueList("Skipped because they changed", skipped, skippedTotal),
          issueList("Could not be removed", failed, failedTotal),
          report.log_file ? el("p", { class: "m-0 text-caption text-body-subtle break-all", text: `A list of every item was saved to ${report.log_file}` }) : null,
        ],
      }),
    );
  }

  async function loadHistory() {
    let entries = [];
    try {
      entries = await getCleanHistory(5);
    } catch {
      // History is optional.
    }
    if (entries.length === 0) {
      history.replaceChildren();
      return;
    }
    history.replaceChildren(
      createCard({
        title: "Recent cleans",
        children: el(
          "ul",
          { class: "m-0 p-0 list-none flex flex-col gap-2" },
          entries.map((e) =>
            el("li", { class: "flex flex-wrap justify-between gap-x-4 text-cell" }, [
              el("span", { class: "text-heading", text: formatTime(e.at_unix) }),
              el("span", {
                text: `${countText(e.removed_count)}, ${formatBytes(e.removed_bytes)}, ${e.mode === "permanent" ? "deleted" : "Recycle Bin"}${e.failed_count ? `, ${e.failed_count} failed` : ""}`,
              }),
            ]),
          ),
        ),
      }),
    );
  }

  root.append(
    sourceTabs,
    sourcePanel,
    infoCaption("fluxCare never removes anything you have not previewed and confirmed."),
    actionBar,
    registry.actionBar,
  );
  render();
  loadHistory();
  return root;
}
