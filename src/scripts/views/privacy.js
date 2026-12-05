import { cleanSummary, cleanableIds, countText, needsAnalysis, resultFor, resultNotes, resultText, selectionTotals, triState } from "../clean-model.js";
import { browserRules, closeFirstText, groupByTopic, openBrowsers, privacyConfirmMessage, topicNote } from "../privacy-model.js";
import { confirmDialog, createButton, createCard, createCheckbox, createMeter, createRadio, el, emptyState, pageHeader, toast } from "../components.js";
import { formatBytes } from "../format.js";
import { cancelScan, cleanRules, listRules, onProgress, scanRules } from "../ipc.js";

// Privacy page: browser data grouped by kind (cache, cookies, history), with one
// row per installed browser. Same safe flow as Clean: analyze, review, confirm.

const MODE_TEXT = {
  permanent: "Delete permanently (recommended: nothing is kept)",
  recycle: "Move to the Recycle Bin (a copy of your data stays there)",
};

export async function renderPrivacy() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px] min-h-full" }, [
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
  };

  const table = el("div", { class: "border border-default rounded-md overflow-hidden" });
  const warning = el("p", { class: "m-0 text-caption text-fg-brand", role: "status" });
  const outcome = el("div");
  const meter = createMeter({ label: "Working", percent: null, text: "" });
  const progress = el("div", { class: "hidden flex flex-col gap-2" }, [
    meter.element,
    el("div", { class: "self-start" }, createButton({ label: "Stop", variant: "secondary", onClick: () => cancelScan().catch(() => {}) })),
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
    { class: "sticky bottom-0 z-10 -mx-8 max-[960px]:-mx-6 mt-auto px-8 max-[960px]:px-6 py-3 bg-page border-t border-default" },
    el("div", { class: "flex flex-wrap items-center justify-end gap-x-4 gap-y-2 max-w-[1000px]" }, [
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
    for (const group of groupByTopic(state.rules)) {
      const ids = group.rules.map((r) => r.id);
      const tri = triState(ids, state.selected);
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
      rows.push(
        el("div", { class: "flex flex-wrap items-center gap-x-4 gap-y-1 px-4 py-3 bg-tint border-b border-default" }, [
          el("div", { class: "flex flex-col gap-1 min-w-[260px] flex-1" }, [
            head.element,
            el("p", { class: "m-0 pl-6 text-caption text-body-subtle", text: topicNote(group.topic) }),
          ]),
          state.report ? el("span", { class: "text-heading", text: `${count.toLocaleString("en-US")} items, ${formatBytes(bytes)}` }) : null,
        ]),
      );
      for (const rule of group.rules) {
        const result = resultFor(state.report, rule.id);
        const notes = resultNotes(result);
        const cb = createCheckbox({
          label: rule.app,
          checked: state.selected.has(rule.id),
          disabled: busy,
          onChange: (on) => setSelected([rule.id], on),
        });
        rows.push(
          el("div", { class: "flex flex-col gap-1 pl-10 pr-4 py-2 border-b border-default last:border-b-0" }, [
            el("div", { class: "flex flex-wrap items-center gap-x-4 gap-y-1" }, [
              el("div", { class: "min-w-[220px] flex-1" }, cb.element),
              rule.running ? el("span", { class: "text-caption text-fg-brand", text: "Open now" }) : null,
              state.report ? el("span", { class: "text-cell", text: resultText(result) }) : null,
            ]),
            ...notes.map((n) => el("p", { class: "m-0 pl-6 text-caption text-body-subtle break-all", text: n })),
          ]),
        );
      }
    }
    table.replaceChildren(...rows);
  }

  function refreshControls() {
    const busy = state.busy !== null;
    const totals = selectionTotals(state.report, state.selected);
    const stale = needsAnalysis(state.report, state.selected);
    const canClean = !busy && !stale && !state.report?.cancelled && cleanableIds(state.report, state.selected).length > 0;
    analyzeButton.disabled = busy || state.selected.size === 0;
    analyzeButton.lastChild.textContent = state.report ? "Analyze again" : "Analyze";
    cleanButton.disabled = !canClean;
    summary.textContent = state.report
      ? `${formatBytes(totals.bytes)} (${countText(totals.count)}) selected`
      : `${state.selected.size} of ${state.rules.length} selected`;
    warning.textContent = closeFirstText(openBrowsers(state.rules, state.selected));
    progress.classList.toggle("hidden", !busy);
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
    meter.update(null, "Starting...");
    const stop = await onProgress((p) => {
      if (p.task !== task) return;
      meter.update(p.total > 0 ? (p.done / p.total) * 100 : null, p.label);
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
    table,
    warning,
    progress,
    createCard({ children: modeBox }),
    outcome,
    el("p", { class: "m-0 text-caption text-body-subtle" }, "fluxCare never removes anything you have not previewed and confirmed. Sign-in sessions end when cookies are removed."),
    actionBar,
  );
  render();
  return root;
}
