import {
  DEFAULT_DIRECTION,
  appMenu,
  appSummary,
  dateText,
  filterApps,
  leftoverConfirm,
  leftoverResult,
  leftoverTotals,
  sizeText,
  sortApps,
  uninstallConfirm,
} from "../uninstall-model.js";
import { attachContextMenu, showContextMenu } from "../context-menu.js";
import {
  confirmDialog,
  createBadge,
  createButton,
  createCard,
  createCheckbox,
  createNotice,
  createSearch,
  el,
  icon,
  infoCaption,
  pageHeader,
  sortHeader,
  toast,
} from "../components.js";
import { formatBytes } from "../format.js";
import { findLeftovers, listInstalledApps, removeLeftovers, uninstallApp } from "../ipc.js";

// Uninstall page (design brief section 9): a searchable, sortable list of
// programs. fluxCare starts the program's own uninstaller, then offers a review
// of folders it left behind. Nothing is removed without a preview and a confirm.

const COLUMNS = [
  { key: "name", label: "Name", align: "left" },
  { key: "publisher", label: "Company", align: "left" },
  { key: "date", label: "Installed", align: "right" },
  { key: "size", label: "Size", align: "right" },
];

const ICON_BUTTON =
  "inline-flex items-center justify-center size-8 shrink-0 rounded-md text-heading cursor-pointer hover:bg-nav-hover disabled:opacity-55 disabled:cursor-not-allowed";

export async function renderUninstall() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px]" }, [
    pageHeader("Uninstall", "Installed programs. fluxCare opens each program's own uninstaller, then helps you review what it left behind."),
  ]);

  const state = { list: [], query: "", sort: { key: "name", dir: "asc" }, selected: null, busy: false, pending: null, leftovers: null, ticked: new Set() };

  const search = createSearch({ label: "Search programs", placeholder: "Search by name, company or version" });
  const summary = el("p", { class: "m-0 text-body-subtle", role: "status", "aria-live": "polite" });
  const head = el("tr");
  const body = el("tbody");
  const follow = el("div", { class: "flex flex-col gap-4" });
  const uninstallButton = createButton({ label: "Uninstall", variant: "danger", iconName: "package-x", disabled: true, onClick: () => startUninstall(selectedApp()) });
  const refreshButton = createButton({ label: "Refresh", variant: "secondary", iconName: "refresh-cw", onClick: () => reload().catch(() => toast("The list could not be refreshed.", "error")) });

  const selectedApp = () => state.list.find((a) => a.id === state.selected) ?? null;

  async function copy(text) {
    try {
      await navigator.clipboard.writeText(text);
      toast("Copied.", "success");
    } catch {
      toast("Could not copy.", "error");
    }
  }

  const menuFor = (app) => appMenu(app, { busy: state.busy, onUninstall: startUninstall, onCopy: copy });

  function renderHead() {
    head.replaceChildren(
      ...COLUMNS.map((c) =>
        sortHeader({
          label: c.label,
          align: c.align,
          active: state.sort.key === c.key,
          dir: state.sort.dir,
          extraClass: "sticky top-0 bg-tint",
          onClick: () => {
            state.sort = state.sort.key === c.key ? { key: c.key, dir: state.sort.dir === "asc" ? "desc" : "asc" } : { key: c.key, dir: DEFAULT_DIRECTION[c.key] };
            render();
          },
        }),
      ),
      el("th", { scope: "col", class: "sticky top-0 bg-tint w-12", "aria-label": "Options" }),
    );
  }

  function renderRows() {
    const visible = sortApps(filterApps(state.list, state.query), state.sort.key, state.sort.dir);
    body.replaceChildren(
      ...visible.map((app) => {
        const selected = app.id === state.selected;
        const menuButton = el(
          "button",
          {
            type: "button",
            class: ICON_BUTTON,
            "aria-label": `More options for ${app.name}`,
            "aria-haspopup": "menu",
            onClick: (event) => {
              event.stopPropagation();
              const box = event.currentTarget.getBoundingClientRect();
              showContextMenu(menuFor(app), box.right - 8, box.bottom);
            },
          },
          icon("ellipsis"),
        );
        const row = el(
          "tr",
          {
            class: `cursor-pointer border-t border-default hover:bg-nav-hover ${selected ? "bg-nav-hover" : ""}`,
            "aria-selected": String(selected),
            tabindex: "0",
            onClick: () => select(app),
            onKeydown: (event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                select(app);
              }
            },
          },
          [
            el("td", { class: "px-3 py-1.5 text-heading" }, [
              el("div", { class: "flex flex-wrap items-center gap-2" }, [app.name, app.blocked ? createBadge("Protected", "info") : null]),
              app.version ? el("div", { class: "text-caption text-body-subtle", text: app.version }) : null,
            ]),
            el("td", { class: "px-3 py-1.5", text: app.publisher ?? "Unknown" }),
            el("td", { class: "px-3 py-1.5 text-right whitespace-nowrap", text: dateText(app) }),
            el("td", { class: "px-3 py-1.5 text-right whitespace-nowrap", text: sizeText(app) }),
            el("td", { class: "px-2 py-1 text-right" }, menuButton),
          ],
        );
        attachContextMenu(row, () => {
          state.selected = app.id;
          renderRows();
          refreshControls();
          return menuFor(app);
        });
        return row;
      }),
    );
    summary.textContent = appSummary(visible.length, state.list.length);
  }

  function refreshControls() {
    const app = selectedApp();
    uninstallButton.disabled = state.busy || !app || !app.can_uninstall;
    uninstallButton.title = app?.blocked ?? "";
  }

  function renderFollow() {
    const parts = [];
    const app = selectedApp();
    if (app?.blocked) parts.push(createNotice({ title: app.name, message: app.blocked }));
    else if (app && !app.can_uninstall) parts.push(createNotice({ title: app.name, message: "This program has no uninstaller registered, so it cannot be removed here." }));
    if (state.pending) {
      parts.push(
        createCard({
          title: `${state.pending.name}: uninstaller opened`,
          children: [
            el("p", { class: "m-0", text: "Follow the uninstaller's steps. When it has finished, refresh the list and check for leftover folders." }),
            el("div", { class: "flex flex-wrap gap-2" }, [
              createButton({ label: "Refresh list", variant: "secondary", iconName: "refresh-cw", onClick: () => reload().catch(() => toast("The list could not be refreshed.", "error")) }),
              createButton({ label: "Check for leftovers", iconName: "search", disabled: state.busy, onClick: () => checkLeftovers() }),
              createButton({ label: "Dismiss", variant: "secondary", onClick: () => { state.pending = null; state.leftovers = null; renderFollow(); } }),
            ]),
          ],
        }),
      );
    }
    if (state.leftovers) parts.push(leftoversCard());
    follow.replaceChildren(...parts);
  }

  function leftoversCard() {
    const items = state.leftovers;
    if (items.length === 0) {
      return createCard({ title: "Leftovers", children: el("p", { class: "m-0", text: "No leftover folders were found for this program." }) });
    }
    const totals = leftoverTotals(items, state.ticked);
    return createCard({
      title: "Possible leftovers",
      children: [
        el("p", { class: "m-0 text-caption text-body-subtle", text: "Folders with the program's name in your user and shared data folders. Review each one; nothing is removed until you confirm." }),
        el(
          "ul",
          { class: "m-0 p-0 list-none flex flex-col gap-2" },
          items.map((l) => {
            const box = createCheckbox({
              label: l.path,
              checked: state.ticked.has(l.path),
              disabled: !l.removable || state.busy,
              onChange: (on) => {
                if (on) state.ticked.add(l.path);
                else state.ticked.delete(l.path);
                renderFollow();
              },
            });
            return el("li", { class: "flex flex-col gap-1" }, [
              el("div", { class: "flex flex-wrap items-center gap-x-4 gap-y-1" }, [
                el("div", { class: "min-w-0 flex-1 break-all" }, box.element),
                el("span", { class: "text-caption text-body-subtle whitespace-nowrap", text: formatBytes(l.size_bytes) }),
              ]),
              l.reason ? el("p", { class: "m-0 pl-6 text-caption text-body-subtle", text: l.reason }) : null,
            ]);
          }),
        ),
        el("div", { class: "flex flex-wrap items-center gap-3" }, [
          createButton({ label: "Move to Recycle Bin", variant: "danger", iconName: "trash-2", disabled: state.busy || totals.count === 0, onClick: () => removeTicked() }),
          el("span", { class: "text-caption text-body-subtle", text: totals.count === 0 ? "Tick the folders to remove." : `${totals.count} selected, ${formatBytes(totals.bytes)}` }),
        ]),
      ],
    });
  }

  function render() {
    renderHead();
    renderRows();
    refreshControls();
    renderFollow();
  }

  function select(app) {
    state.selected = app.id;
    renderRows();
    refreshControls();
    renderFollow();
  }

  async function reload() {
    state.list = await listInstalledApps();
    if (state.selected && !selectedApp()) state.selected = null;
    render();
  }

  async function startUninstall(app) {
    if (!app || !app.can_uninstall || state.busy) return;
    const ok = await confirmDialog({ title: "Open the uninstaller?", message: uninstallConfirm(app), confirmLabel: "Open uninstaller", destructive: true });
    if (!ok) return;
    state.busy = true;
    refreshControls();
    try {
      await uninstallApp(app.id);
      state.pending = { name: app.name, installLocation: app.install_location };
      state.leftovers = null;
      state.ticked = new Set();
      toast(`The uninstaller for ${app.name} was opened.`, "success");
    } catch (error) {
      toast(error?.message ?? "The uninstaller could not be opened.", "error");
    }
    state.busy = false;
    render();
  }

  async function checkLeftovers() {
    if (!state.pending) return;
    state.busy = true;
    renderFollow();
    try {
      state.leftovers = await findLeftovers(state.pending.name, state.pending.installLocation);
      state.ticked = new Set(state.leftovers.filter((l) => l.removable).map((l) => l.path));
    } catch (error) {
      state.leftovers = null;
      toast(error?.message ?? "The check failed.", "error");
    }
    state.busy = false;
    renderFollow();
  }

  async function removeTicked() {
    const totals = leftoverTotals(state.leftovers, state.ticked);
    if (totals.count === 0) return;
    const ok = await confirmDialog({ title: "Move to the Recycle Bin?", message: leftoverConfirm(totals), confirmLabel: "Move to Recycle Bin", destructive: true, confirmIcon: "trash-2" });
    if (!ok) return;
    state.busy = true;
    renderFollow();
    try {
      const report = await removeLeftovers(state.pending.name, state.pending.installLocation, [...state.ticked]);
      toast(leftoverResult(report), report.failed.length > 0 ? "info" : "success");
      state.leftovers = await findLeftovers(state.pending.name, state.pending.installLocation).catch(() => []);
      state.ticked = new Set();
    } catch (error) {
      toast(error?.message ?? "The folders could not be removed.", "error");
    }
    state.busy = false;
    renderFollow();
  }

  search.input.addEventListener("input", () => {
    state.query = search.input.value;
    renderRows();
  });

  try {
    await reload();
  } catch (error) {
    root.append(createCard({ title: "Uninstall", children: el("p", { text: error?.message ?? "The program list could not be read." }) }));
    return root;
  }

  // After an uninstaller finishes, coming back to the window refreshes the list.
  const onFocus = () => {
    if (!root.isConnected) {
      window.removeEventListener("focus", onFocus);
      return;
    }
    if (state.pending && !state.busy) reload().catch(() => {});
  };
  window.addEventListener("focus", onFocus);

  root.append(
    el("div", { class: "flex flex-wrap items-center gap-3" }, [search.element, refreshButton, uninstallButton]),
    summary,
    el("div", { class: "max-h-[48vh] overflow-auto border border-default rounded-md" },
      el("table", { class: "w-full text-cell border-collapse" }, [
        el("caption", { class: "sr-only", text: "Installed programs" }),
        el("thead", {}, head),
        body,
      ])),
    follow,
    infoCaption("Sizes and dates are what each program reported. Microsoft Store apps and Windows updates are not listed. fluxCare never removes program folders itself."),
  );
  return root;
}
