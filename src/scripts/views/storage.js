import {
  DUPLICATE_SIZES,
  LARGE_SIZES,
  TABS,
  dateText,
  defaultDuplicateTicks,
  fileName,
  folderOf,
  removeConfirm,
  removeResult,
  selectionTotals,
  sharePercent,
  summaryText,
  wouldRemoveAll,
} from "../storage-model.js";
import {
  confirmDialog,
  createButton,
  createCard,
  createCheckbox,
  createSelect,
  el,
  icon,
  infoCaption,
  pageHeader,
  toast,
} from "../components.js";
import { formatBytes } from "../format.js";
import {
  cancelStorageScan,
  listStorageTargets,
  onProgress,
  pickStorageFolder,
  removeStorageFiles,
  storageDuplicates,
  storageFolderSizes,
  storageLargeFiles,
} from "../ipc.js";

// Storage page: where disk space goes. Scans only read. Files are removed only
// from the Large files and Duplicates results, only to the Recycle Bin, and only
// after a preview and a confirmation.

export async function renderStorage() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px]" }, [
    pageHeader("Storage", "See where disk space goes. Scanning only reads; nothing is removed unless you choose files and confirm."),
  ]);

  const state = { tab: "sizes", targets: [], target: null, result: { sizes: null, large: null, duplicates: null }, ticked: new Set(), busy: false, largeMb: 100, dupKb: 1024 };

  const tabs = el("div", { class: "flex flex-wrap gap-1 border-b border-default", role: "tablist", "aria-label": "Storage" });
  const controls = el("div", { class: "flex flex-wrap items-center gap-3" });
  const status = el("p", { class: "m-0 text-body-subtle", role: "status", "aria-live": "polite" });
  const results = el("div", { class: "flex flex-col gap-4" });

  try {
    state.targets = await listStorageTargets();
  } catch (error) {
    root.append(createCard({ title: "Storage", children: el("p", { text: error?.message ?? "The locations could not be listed." }) }));
    return root;
  }
  state.target = state.targets.find((t) => t.id === "known:downloads")?.id ?? state.targets[0]?.id ?? null;

  const targetPath = () => state.targets.find((t) => t.id === state.target)?.path ?? "";

  function renderTabs() {
    tabs.replaceChildren(
      ...TABS.map((tab) =>
        el(
          "button",
          {
            type: "button",
            role: "tab",
            "aria-selected": String(tab.id === state.tab),
            tabindex: tab.id === state.tab ? "0" : "-1",
            disabled: state.busy,
            class:
              "flex items-center gap-2 min-h-10 px-4 py-2 -mb-px border-b-2 border-transparent text-heading cursor-pointer hover:bg-nav-hover disabled:cursor-not-allowed aria-selected:border-brand aria-selected:text-fg-brand",
            onClick: () => {
              state.tab = tab.id;
              state.ticked = new Set();
              render();
            },
          },
          tab.label,
        ),
      ),
    );
  }

  function renderControls() {
    const locations = createSelect({
      label: "Location",
      value: state.target,
      width: "w-56",
      disabled: state.busy,
      options: state.targets.map((t) => ({ value: t.id, text: `${t.label}` })),
    });
    locations.select.addEventListener("change", () => {
      state.target = locations.select.value;
      state.result = { sizes: null, large: null, duplicates: null };
      state.ticked = new Set();
      render();
    });
    const parts = [
      locations.element,
      createButton({ label: "Choose folder", variant: "secondary", iconName: "folder-open", disabled: state.busy, onClick: chooseFolder }),
    ];
    if (state.tab === "large") {
      const size = createSelect({ label: "Size", value: String(state.largeMb), width: "w-44", disabled: state.busy, options: LARGE_SIZES.map((o) => ({ value: String(o.value), text: o.label })) });
      size.select.addEventListener("change", () => { state.largeMb = Number(size.select.value); });
      parts.push(size.element);
    }
    if (state.tab === "duplicates") {
      const size = createSelect({ label: "Size", value: String(state.dupKb), width: "w-44", disabled: state.busy, options: DUPLICATE_SIZES.map((o) => ({ value: String(o.value), text: o.label })) });
      size.select.addEventListener("change", () => { state.dupKb = Number(size.select.value); });
      parts.push(size.element);
    }
    parts.push(
      state.busy
        ? createButton({ label: "Stop", variant: "secondary", iconName: "x", onClick: () => cancelStorageScan() })
        : createButton({ label: "Scan", iconName: "search", disabled: !state.target, onClick: scan }),
    );
    controls.replaceChildren(...parts);
  }

  async function chooseFolder() {
    try {
      const picked = await pickStorageFolder();
      if (!picked) return;
      state.targets = await listStorageTargets();
      state.target = picked.id;
      state.result = { sizes: null, large: null, duplicates: null };
      render();
    } catch (error) {
      toast(error?.message ?? "The folder could not be used.", "error");
    }
  }

  async function scan() {
    if (!state.target || state.busy) return;
    state.busy = true;
    state.ticked = new Set();
    status.textContent = "Scanning. Nothing is changed.";
    render();
    const stop = await onProgress((p) => {
      if (p.task === "storage") status.textContent = `Scanning: ${p.label}`;
    });
    try {
      if (state.tab === "sizes") state.result.sizes = await storageFolderSizes(state.target);
      else if (state.tab === "large") state.result.large = await storageLargeFiles(state.target, state.largeMb);
      else {
        state.result.duplicates = await storageDuplicates(state.target, state.dupKb);
        if (!state.result.duplicates.cancelled) state.ticked = defaultDuplicateTicks(state.result.duplicates.groups);
      }
      status.textContent = "";
    } catch (error) {
      status.textContent = "";
      toast(error?.message ?? "The scan failed.", "error");
    } finally {
      stop();
    }
    state.busy = false;
    render();
  }

  function sizesView(report) {
    const rows = report.entries.map((e) =>
      el("tr", { class: "border-t border-default" }, [
        el("td", { class: "px-3 py-1.5 text-heading max-w-0" }, [
          el("div", { class: "flex items-center gap-2 min-w-0" }, [icon(e.is_dir ? "folder" : "file"), el("span", { class: "truncate", text: e.name, title: e.path })]),
        ]),
        el("td", { class: "px-3 py-1.5 w-40 hidden min-[720px]:table-cell" },
          el("div", { class: "h-2 w-full rounded-full bg-default overflow-hidden", "aria-hidden": "true" },
            el("div", { class: "h-2 rounded-full bg-brand", style: `width:${sharePercent(e.size, report.total_bytes)}%` }))),
        el("td", { class: "px-3 py-1.5 text-right whitespace-nowrap text-heading", text: formatBytes(e.size) }),
        el("td", { class: "px-3 py-1.5 text-right whitespace-nowrap", text: e.is_dir ? `${e.files.toLocaleString("en-US")} files` : "" }),
      ]),
    );
    return [
      el("p", { class: "m-0 text-body-subtle", text: summaryText(report, "sizes") }),
      el("div", { class: "max-h-[48vh] overflow-auto border border-default rounded-md" },
        el("table", { class: "w-full table-fixed text-cell border-collapse" }, [
          el("caption", { class: "sr-only", text: `What is inside ${report.root}` }),
          el("tbody", {}, rows),
        ])),
    ];
  }

  function fileRow(file, extra) {
    const box = createCheckbox({
      label: "",
      checked: state.ticked.has(file.path),
      disabled: state.busy,
      onChange: (on) => {
        if (on && extra?.group && wouldRemoveAll(extra.group, state.ticked, file.path)) {
          toast("Keep at least one copy of each file.", "info");
          render();
          return;
        }
        if (on) state.ticked.add(file.path);
        else state.ticked.delete(file.path);
        renderResults();
      },
    });
    box.element.setAttribute("aria-label", `Select ${fileName(file.path)}`);
    return el("li", { class: "flex items-start gap-3 py-1.5" }, [
      box.element,
      el("div", { class: "min-w-0 flex-1" }, [
        el("div", { class: "text-heading truncate", text: fileName(file.path), title: file.path }),
        el("div", { class: "text-caption text-body-subtle break-all", text: `${folderOf(file.path)}  ·  ${dateText(file.modified)}` }),
      ]),
      el("span", { class: "text-heading whitespace-nowrap", text: formatBytes(file.size) }),
    ]);
  }

  function removeBar(files) {
    const totals = selectionTotals(files, state.ticked);
    return el("div", { class: "flex flex-wrap items-center gap-3" }, [
      createButton({ label: "Move to Recycle Bin", variant: "danger", iconName: "trash-2", disabled: state.busy || totals.count === 0, onClick: removeTicked }),
      el("span", { class: "text-caption text-body-subtle", text: totals.count === 0 ? "Tick the files to remove." : `${totals.count} selected, ${formatBytes(totals.bytes)}` }),
    ]);
  }

  function largeView(report) {
    return [
      el("p", { class: "m-0 text-body-subtle", text: summaryText(report, "large") }),
      report.files.length === 0
        ? createCard({ title: "Nothing found", children: el("p", { class: "m-0", text: "No files this large were found here." }) })
        : el("ul", { class: "m-0 p-0 list-none max-h-[48vh] overflow-auto border border-default rounded-md px-3 divide-y divide-[var(--color-border-default)]" }, report.files.map((f) => fileRow(f))),
      report.files.length === 0 ? null : removeBar(report.files),
    ];
  }

  function duplicatesView(report) {
    const all = report.groups.flatMap((g) => g.files);
    return [
      el("p", { class: "m-0 text-body-subtle", text: summaryText(report, "duplicates") }),
      report.groups.length === 0
        ? createCard({ title: "No duplicates", children: el("p", { class: "m-0", text: "No identical files were found here. Windows and program folders are not searched." }) })
        : el("div", { class: "flex flex-col gap-3 max-h-[52vh] overflow-auto" },
            report.groups.map((g) =>
              createCard({
                title: `${g.files.length} copies of ${fileName(g.files[0].path)}`,
                children: [
                  el("p", { class: "m-0 -mt-2 text-caption text-body-subtle", text: `${formatBytes(g.size)} each. One copy always stays.` }),
                  el("ul", { class: "m-0 p-0 list-none" }, g.files.map((f) => fileRow(f, { group: g }))),
                ],
              }))),
      report.groups.length === 0 ? null : removeBar(all),
    ];
  }

  async function removeTicked() {
    const report = state.tab === "large" ? state.result.large : state.result.duplicates;
    const files = state.tab === "large" ? report.files : report.groups.flatMap((g) => g.files);
    const totals = selectionTotals(files, state.ticked);
    if (totals.count === 0) return;
    const ok = await confirmDialog({ title: "Move to the Recycle Bin?", message: removeConfirm(totals), confirmLabel: "Move to Recycle Bin", destructive: true, confirmIcon: "trash-2" });
    if (!ok) return;
    state.busy = true;
    render();
    try {
      const outcome = await removeStorageFiles([...state.ticked]);
      toast(removeResult(outcome), outcome.failed.length > 0 ? "info" : "success");
      const gone = new Set(files.filter((f) => state.ticked.has(f.path) && !outcome.failed.some((x) => x.path === f.path)).map((f) => f.path));
      if (state.tab === "large") {
        state.result.large = { ...report, files: report.files.filter((f) => !gone.has(f.path)) };
      } else {
        const groups = report.groups
          .map((g) => ({ ...g, files: g.files.filter((f) => !gone.has(f.path)) }))
          .filter((g) => g.files.length > 1);
        state.result.duplicates = { ...report, groups, wasted_bytes: groups.reduce((sum, g) => sum + g.size * (g.files.length - 1), 0) };
      }
      state.ticked = new Set();
    } catch (error) {
      toast(error?.message ?? "The files could not be moved.", "error");
    }
    state.busy = false;
    render();
  }

  function renderResults() {
    const key = state.tab === "sizes" ? "sizes" : state.tab;
    const report = state.result[key];
    if (!report) {
      results.replaceChildren(
        createCard({
          title: TABS.find((t) => t.id === state.tab).label,
          children: el("p", { class: "m-0", text: `Choose a location and press Scan. ${targetPath()}` }),
        }),
      );
      return;
    }
    const view = state.tab === "sizes" ? sizesView(report) : state.tab === "large" ? largeView(report) : duplicatesView(report);
    results.replaceChildren(...view.filter(Boolean));
  }

  function render() {
    renderTabs();
    renderControls();
    renderResults();
  }

  render();
  root.append(
    tabs,
    controls,
    status,
    results,
    infoCaption("Links to other folders are not followed. Files go to the Recycle Bin, never straight to deletion. Windows and program folders are protected and not searched for duplicates."),
  );
  return root;
}
