import { cleanSummary, cleanableIds, countText, needsAnalysis, resultFor, resultNotes, resultText, selectionTotals, triState } from "../clean-model.js";
import { browserRules, closeFirstTitle, groupByTopic, openBrowsers, privacyConfirmMessage, topicCaution, topicNote } from "../privacy-model.js";
import {
  confirmDialog,
  createBadge,
  createButton,
  createCard,
  createCheckbox,
  createMeter,
  createNotice,
  createRadio,
  el,
  emptyState,
  icon,
  infoCaption,
  pageHeader,
  toast,
} from "../components.js";
import { formatBytes } from "../format.js";
import { cancelScan, cleanRules, listRules, onProgress, scanRules } from "../ipc.js";

// Privacy page: browser data grouped by kind (cache, cookies, history), with one
// row per installed browser. Same safe flow as Clean: analyze, review, confirm.

const ICON_BUTTON = "inline-flex items-center justify-center size-6 shrink-0 rounded-sm text-heading cursor-pointer hover:bg-nav-hover";

function chevron(open) {
  const node = icon(open ? "chevron-up" : "chevron-down");
  node.classList.add("size-4");
  return node;
}

function noteLine(text, extra = "") {
  const symbol = icon("info");
  symbol.classList.add("size-4", "shrink-0", "mt-px");
  return el("p", { class: `m-0 flex items-start gap-1.5 text-caption ${extra}` }, [symbol, text]);
}

const MODE_TEXT = {
  permanent: "Delete permanently (recommended: nothing is kept)",
  recycle: "Move to the Recycle Bin (a copy of your data stays there)",
};

export async function renderPrivacy() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px] min-h-full [&>header]:mb-2" }, [
    pageHeader("Privacy", "Remove browser cache, cookies and history. Passwords, bookmarks and extensions are never touched."),
  ]);

  let rules;
  try {
    rules = browserRules(await listRules());
  } catch (error) {
    root.append(createCard({ title: "Privacy", children: el("p", { text: error?.message ?? "The browser rules could not be loaded." }) }));
    return root;
  }
  if (rules.length === 0) {
    root.append(emptyState({ iconName: "eye-off", title: "No browsers found", message: "fluxCare looks for Chrome, Edge, Brave, Vivaldi and Firefox data on this PC." }));
    return root;
  }

  const state = {
    rules,
    selected: new Set(rules.filter((r) => r.default_on).map((r) => r.id)),
    report: null,
    mode: "permanent",
    busy: null,
    open: new Set(groupByTopic(rules).map((g) => g.topic)), // expanded groups
  };

  const tableBody = el("tbody");
  const table = el("div", { class: "overflow-x-auto bg-page border border-default rounded-md" },
    el("table", { class: "w-full border-collapse text-cell" }, [
      el("caption", { class: "sr-only", text: "Browser data. Totals count ticked items only." }),
      el("thead", {}, el("tr", { class: "h-9 text-body-subtle" }, [
        el("th", { scope: "col", class: "px-3 py-1.5 text-left font-normal", text: "Name" }),
        el("th", { scope: "col", class: "w-24 px-3 py-1.5 text-right font-normal", text: "Items" }),
        el("th", { scope: "col", class: "w-28 px-3 py-1.5 text-right font-normal", text: "Size" }),
      ])),
      tableBody,
    ]));
  const resultsTitle = el("h2", { class: "text-section" });
  const resultsNote = el("span", { class: "ml-auto text-caption text-body-subtle" });
  const resultsCard = createCard({
    children: [el("div", { class: "flex flex-wrap items-baseline gap-x-2 gap-y-1" }, [resultsTitle, resultsNote]), table],
  });
  const warning = el("div", { role: "status" });
  const outcome = el("div");
  const meter = createMeter({ label: "Working", percent: null, text: "" });
  const progressTitle = el("h2", { class: "text-section" });
  const progress = el("section", { class: "hidden flex-col gap-3 p-4 bg-tint border border-default rounded-md" }, [
    progressTitle,
    meter.element,
    el("div", { class: "self-start" }, createButton({ label: "Stop", variant: "secondary", iconName: "circle-stop", onClick: () => cancelScan().catch(() => {}) })),
  ]);
  const summary = el("p", { class: "m-0 text-heading" });
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const analyzeButton = createButton({ label: "Analyze", variant: "secondary", iconName: "search", onClick: () => analyze() });
  const cleanButton = createButton({ label: "Clean", iconName: "brush-cleaning", onClick: () => clean() });

  const modeBox = el("fieldset", { class: "flex flex-col gap-2 m-0 p-0 border-0" }, [
    el("legend", { class: "mb-1 text-heading", text: "When cleaning" }),
    ...["permanent", "recycle"].map((value) =>
      createRadio({ name: "privacy-mode", value, label: MODE_TEXT[value], checked: state.mode === value, onChange: (v) => { state.mode = v; } }),
    ),
  ]);

  const actionBar = el(
    "div",
    { class: "sticky -bottom-6 min-[960px]:-bottom-8 z-10 -mx-6 -mb-6 min-[960px]:-mx-8 min-[960px]:-mb-8 mt-auto px-6 min-[960px]:px-8 py-3 bg-page border-t border-default" },
    el("div", { class: "flex flex-wrap items-center justify-end gap-x-4 gap-y-2 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px]" }, [
      el("div", { class: "mr-auto flex flex-col" }, [summary, status]),
      analyzeButton,
      cleanButton,
    ]),
  );

  function setSelected(ids, on) {
    for (const id of ids) {
      if (on) state.selected.add(id);
      else state.selected.delete(id);
    }
    render();
  }

  function renderTable() {
    const busy = state.busy !== null;
    const rows = [];
    const cells = (count, bytes) => [
      el("td", { class: "px-3 py-2 text-right align-top whitespace-nowrap", text: state.report ? count.toLocaleString("en-US") : "" }),
      el("td", { class: "px-3 py-2 text-right align-top whitespace-nowrap", text: state.report ? formatBytes(bytes) : "" }),
    ];
    for (const group of groupByTopic(state.rules)) {
      const ids = group.rules.map((r) => r.id);
      const tri = triState(ids, state.selected);
      const open = state.open.has(group.topic);
      const chosen = group.rules.map((r) => resultFor(state.report, r.id)).filter((r, i) => r?.status === "scanned" && state.selected.has(group.rules[i].id));
      const count = chosen.reduce((sum, r) => sum + r.item_count, 0);
      const bytes = chosen.reduce((sum, r) => sum + r.total_bytes, 0);
      const head = createCheckbox({
        label: group.topic,
        checked: tri === "all",
        indeterminate: tri === "some",
        disabled: busy,
        onChange: (on) => setSelected(ids, on),
      });
      const caution = topicCaution(group.topic);
      rows.push(
        el("tr", { class: "border-t border-default first:border-t-0 bg-tint text-heading" }, [
          el("td", { class: "px-3 py-2" }, el("div", { class: "flex flex-col gap-0.5" }, [
            el("div", { class: "flex items-center gap-2" }, [
              el("button", {
                type: "button",
                class: ICON_BUTTON,
                "aria-expanded": String(open),
                "aria-label": `${open ? "Hide" : "Show"} browsers for ${group.topic}`,
                onClick: () => {
                  if (open) state.open.delete(group.topic);
                  else state.open.add(group.topic);
                  renderTable();
                },
              }, chevron(open)),
              head.element,
            ]),
            el("p", { class: "m-0 pl-14 text-caption text-body-subtle", text: topicNote(group.topic) }),
            caution ? noteLine(caution, "pl-14 text-fg-brand") : null,
          ])),
          ...cells(count, bytes),
        ]),
      );
      if (!open) continue;
      for (const rule of group.rules) {
        const result = resultFor(state.report, rule.id);
        const notes = resultNotes(result);
        const scanned = result?.status === "scanned";
        const cb = createCheckbox({
          label: rule.app,
          checked: state.selected.has(rule.id),
          disabled: busy,
          onChange: (on) => setSelected([rule.id], on),
        });
        rows.push(
          el("tr", { class: "border-t border-default" }, [
            el("td", { class: "pl-[60px] pr-3 py-2" }, el("div", { class: "flex flex-col gap-1" }, [
              el("div", { class: "flex flex-wrap items-center gap-2" }, [
                cb.element,
                rule.running ? createBadge("Open, close to clean", "info", "info") : null,
                state.report && !scanned ? el("span", { class: "text-caption text-body-subtle", text: resultText(result) }) : null,
              ]),
              ...notes.map((n) => el("p", { class: "m-0 pl-6 text-caption text-body-subtle break-all", text: n })),
            ])),
            ...cells(scanned ? result.item_count : 0, scanned ? result.total_bytes : 0),
          ]),
        );
      }
    }
    tableBody.replaceChildren(...rows);
    resultsTitle.textContent = state.report ? "Analysis results" : "What to check";
    resultsNote.textContent = state.report ? "Nothing has been removed yet." : "Choose Analyze to see sizes. Nothing is removed until you confirm.";
  }

  function refreshControls() {
    const busy = state.busy !== null;
    const totals = selectionTotals(state.report, state.selected);
    const stale = needsAnalysis(state.report, state.selected);
    const canClean = !busy && !stale && !state.report?.cancelled && cleanableIds(state.report, state.selected).length > 0;
    analyzeButton.disabled = busy || state.selected.size === 0;
    analyzeButton.lastChild.textContent = state.report ? "Analyze again" : "Analyze";
    analyzeButton.querySelector(".icon")?.replaceWith(icon(state.report ? "refresh-cw" : "search"));
    cleanButton.disabled = !canClean;
    summary.textContent = state.report
      ? `${formatBytes(totals.bytes)} (${countText(totals.count)}) selected`
      : `${state.selected.size} of ${state.rules.length} selected`;
    const open = openBrowsers(state.rules, state.selected);
    warning.replaceChildren(
      open.length
        ? createNotice({
            title: closeFirstTitle(open),
            message: "Files a browser has open are skipped. fluxCare never closes programs for you.",
            role: "none",
          })
        : "",
    );
    progress.classList.toggle("hidden", !busy);
    progress.classList.toggle("flex", busy);
    progressTitle.textContent = state.busy === "clean" ? "Cleaning" : "Analyzing";
    if (busy) return;
    if (state.selected.size === 0) status.textContent = "Tick at least one item, then choose Analyze.";
    else if (!state.report) status.textContent = "Analyzing changes nothing on your PC.";
    else if (state.report.cancelled) status.textContent = "The analysis was stopped, so cleaning is off. Analyze again to finish.";
    else if (stale) status.textContent = "Your selection changed. Analyze again to include the new items.";
    else status.textContent = totals.count === 0 ? "Nothing to clean in the ticked items." : "Review the list, then choose Clean.";
  }

  function render() {
    renderTable();
    refreshControls();
  }

  async function withProgress(task, work) {
    meter.update(null, "", "Starting...");
    const stop = await onProgress((p) => {
      if (p.task !== task) return;
      const percent = p.total > 0 ? (p.done / p.total) * 100 : null;
      meter.update(percent, percent == null ? "" : `${Math.round(percent)}%`, p.label);
      status.textContent = `${task === "scan" ? "Analyzing" : "Cleaning"}: ${p.label}`;
    });
    try {
      return await work();
    } finally {
      stop();
    }
  }

  async function analyze() {
    const ids = state.rules.filter((r) => state.selected.has(r.id)).map((r) => r.id);
    if (ids.length === 0) return;
    outcome.replaceChildren();
    state.busy = "scan";
    render();
    try {
      state.report = await withProgress("scan", () => scanRules(ids));
      if (state.report.cancelled) toast("Analysis stopped. Results are incomplete, so cleaning is turned off.", "info");
    } catch (error) {
      state.report = null;
      toast(error?.message ?? "The analysis failed.", "error");
    }
    state.busy = null;
    render();
  }

  async function clean() {
    const ids = cleanableIds(state.report, state.selected);
    const totals = selectionTotals(state.report, state.selected);
    if (ids.length === 0 || state.report.cancelled) return;
    const ok = await confirmDialog({
      title: state.mode === "permanent" ? "Delete browser data?" : "Move browser data to the Recycle Bin?",
      message: privacyConfirmMessage(totals, state.mode, openBrowsers(state.rules, new Set(ids))),
      confirmLabel: state.mode === "permanent" ? "Delete permanently" : "Move to Recycle Bin",
      destructive: true,
      confirmIcon: "trash-2",
    });
    if (!ok) return;
    state.busy = "clean";
    render();
    try {
      const report = await withProgress("clean", () => cleanRules(state.report.scan_id, ids, state.mode));
      state.report = null;
      outcome.replaceChildren(
        createCard({
          title: "Result",
          children: [
            el("p", { class: "m-0 text-heading", text: cleanSummary(report) }),
            report.log_file ? el("p", { class: "m-0 text-caption text-body-subtle break-all", text: `A list of every item was saved to ${report.log_file}` }) : null,
          ],
        }),
      );
      toast(cleanSummary(report), report.failed_count > 0 ? "info" : "success");
    } catch (error) {
      toast(error?.message ?? "Cleaning failed.", "error");
      state.report = null;
    }
    state.busy = null;
    render();
    status.textContent = "Done. Analyze again to see what is left.";
  }

  root.append(
    warning,
    progress,
    resultsCard,
    createCard({ children: modeBox }),
    outcome,
    infoCaption("fluxCare never removes anything you have not previewed and confirmed. Passwords, bookmarks and extensions are never touched."),
    actionBar,
  );
  render();
  return root;
}
