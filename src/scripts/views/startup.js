import { TABS, changeText, filterStartup, menuItems, restorable, startupConfirm, startupCounts, startupNote, startupSummary } from "../startup-model.js";
import { attachContextMenu, showContextMenu } from "../context-menu.js";
import { confirmDialog, createBadge, createButton, createCard, el, icon, pageHeader, toast } from "../components.js";
import { listStartupChanges, listStartupEntries, setStartupEnabled } from "../ipc.js";

// Startup page (design brief section 8): tabs, one toggle row per program with
// its path under the name, a row menu, and a list of changes that can be undone.

const FIELD = "h-10 rounded-sm border border-control bg-page text-heading text-cell px-3";
const ICON_BUTTON =
  "inline-flex items-center justify-center size-8 shrink-0 rounded-md text-heading cursor-pointer hover:bg-nav-hover disabled:opacity-55 disabled:cursor-not-allowed";

function formatTime(unixSeconds) {
  return new Date(unixSeconds * 1000).toLocaleString();
}

/** Flowbite-style toggle. A real switch for screen readers; a fill plus the word On or Off for everyone. */
function createSwitch({ checked, label, disabled, onToggle }) {
  const knob = el("span", { class: "block size-4 rounded-full bg-heading translate-x-1 group-aria-checked:translate-x-6 group-aria-checked:bg-on-action" });
  const track = el(
    "button",
    {
      type: "button",
      role: "switch",
      "aria-checked": String(checked),
      "aria-label": label,
      disabled,
      class:
        "group inline-flex items-center w-11 h-6 shrink-0 rounded-full border border-control cursor-pointer aria-checked:bg-brand aria-checked:border-transparent disabled:opacity-55 disabled:cursor-not-allowed",
      onClick: onToggle,
    },
    knob,
  );
  return el("div", { class: "inline-flex items-center gap-2" }, [track, el("span", { class: "w-7 text-caption", text: checked ? "On" : "Off" })]);
}

export async function renderStartup() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px]" }, [
    pageHeader("Startup", "Programs that start with Windows. Turning one off does not remove it, and you can turn it back on here."),
  ]);

  const state = { tab: "apps", list: [], changes: [], query: "", filter: "all", busy: false };

  const tabs = el("div", { class: "flex flex-wrap gap-1 border-b border-default", role: "tablist", "aria-label": "Startup" });
  const panel = el("div", { id: "startup-panel", role: "tabpanel", class: "flex flex-col gap-4" });

  const summary = el("p", { class: "m-0 text-body-subtle", role: "status", "aria-live": "polite" });
  const search = el("input", { type: "search", placeholder: "Search by name, company or path", "aria-label": "Search startup programs", class: `${FIELD} w-full max-w-[320px]` });
  const filter = el("select", { "aria-label": "Show", class: FIELD }, [
    el("option", { value: "all", text: "All entries" }),
    el("option", { value: "on", text: "Starting with Windows" }),
    el("option", { value: "off", text: "Turned off" }),
  ]);
  const body = el("tbody");
  const restoreBox = el("div");

  async function copy(text) {
    try {
      await navigator.clipboard.writeText(text);
      toast("Copied.", "success");
    } catch {
      toast("Could not copy.", "error");
    }
  }

  function rowMenu(entry) {
    return menuItems(entry, { busy: state.busy, onToggle: toggle, onCopy: copy });
  }

  function renderRows() {
    const visible = filterStartup(state.list, state.query, state.filter);
    body.replaceChildren(
      ...visible.map((entry) => {
        const note = startupNote(entry);
        const menuButton = el(
          "button",
          {
            type: "button",
            class: ICON_BUTTON,
            "aria-label": `More options for ${entry.name}`,
            "aria-haspopup": "menu",
            onClick: (event) => {
              const box = event.currentTarget.getBoundingClientRect();
              showContextMenu(rowMenu(entry), box.right - 8, box.bottom);
            },
          },
          icon("ellipsis"),
        );
        const row = el("tr", { class: "border-t border-default align-top" }, [
          el("td", { class: "px-3 py-2" }, [
            el("div", { class: "flex flex-wrap items-center gap-2 text-heading" }, [
              entry.name,
              entry.file_exists === false ? createBadge("Missing file", "info") : null,
              entry.all_users ? createBadge("All users") : null,
            ]),
            el("div", { class: "text-caption text-body-subtle break-all", text: entry.command }),
            note ? el("div", { class: "text-caption text-body-subtle", text: note }) : null,
          ]),
          el("td", { class: "px-3 py-2", text: entry.publisher ?? "Unknown" }),
          el("td", { class: "px-3 py-2" }, createSwitch({
            checked: entry.enabled,
            label: `${entry.name} starts with Windows`,
            disabled: state.busy,
            onToggle: () => toggle(entry),
          })),
          el("td", { class: "px-2 py-1.5 text-right" }, menuButton),
        ]);
        attachContextMenu(row, () => rowMenu(entry));
        return row;
      }),
    );
    summary.textContent = startupSummary(visible.length, startupCounts(state.list));
  }

  function renderRestore() {
    const items = restorable(state.changes, state.list);
    if (items.length === 0) {
      restoreBox.replaceChildren();
      return;
    }
    restoreBox.replaceChildren(
      createCard({
        title: "Changes you can undo",
        children: [
          el(
            "ul",
            { class: "m-0 p-0 list-none flex flex-col gap-2" },
            items.map(({ change, entry }) =>
              el("li", { class: "flex flex-wrap items-center gap-x-4 gap-y-1" }, [
                el("span", { class: "text-caption text-body-subtle min-w-44", text: formatTime(change.at_unix) }),
                el("span", { class: "text-heading flex-1", text: changeText(change) }),
                createButton({ label: "Restore", variant: "secondary", iconName: "rotate-ccw", disabled: state.busy, onClick: () => restore(change, entry) }),
              ]),
            ),
          ),
        ],
      }),
    );
  }

  function render() {
    renderRows();
    renderRestore();
  }

  async function reload() {
    const [list, changes] = await Promise.all([listStartupEntries(), listStartupChanges(20).catch(() => [])]);
    state.list = list;
    state.changes = changes;
    render();
  }

  async function apply(entry, enable, doneText) {
    state.busy = true;
    render();
    try {
      await setStartupEnabled(entry.id, enable);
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

  async function toggle(entry) {
    if (state.busy) return;
    const enable = !entry.enabled;
    const ok = await confirmDialog({
      title: enable ? "Turn on?" : "Turn off?",
      message: startupConfirm(entry, enable),
      confirmLabel: enable ? "Turn on" : "Turn off",
      destructive: !enable,
    });
    if (!ok) return;
    await apply(entry, enable, `${entry.name} is now ${enable ? "on" : "off"}.`);
  }

  async function restore(change, entry) {
    const ok = await confirmDialog({
      title: "Restore the original setting?",
      message: `${entry.name} will be turned ${change.was_enabled ? "on" : "off"} again, as it was before.`,
      confirmLabel: "Restore",
    });
    if (!ok) return;
    await apply(entry, change.was_enabled, `${entry.name} is back to ${change.was_enabled ? "on" : "off"}.`);
  }

  search.addEventListener("input", () => {
    state.query = search.value;
    renderRows();
  });
  filter.addEventListener("change", () => {
    state.filter = filter.value;
    renderRows();
  });

  const table = el("div", { class: "max-h-[44vh] overflow-auto border border-default rounded-md" },
    el("table", { class: "w-full text-cell border-collapse" }, [
      el("caption", { class: "sr-only", text: "Programs that start with Windows" }),
      el("thead", {}, el("tr", {}, ["Name", "Company", "Starts with Windows", ""].map((label, i) =>
        el("th", { scope: "col", class: "sticky top-0 px-3 py-2 bg-tint font-normal text-left", ...(i === 3 ? { "aria-label": "Options" } : {}), text: label })))),
      body,
    ]));

  function renderPanel() {
    const active = TABS.find((t) => t.id === state.tab);
    if (state.tab === "apps") {
      panel.replaceChildren(
        el("div", { class: "flex flex-wrap items-center gap-3" }, [search, filter, createButton({ label: "Refresh", variant: "secondary", iconName: "refresh-cw", onClick: () => reload().catch(() => toast("The list could not be refreshed.", "error")) })]),
        summary,
        table,
        restoreBox,
        el("p", { class: "m-0 text-caption text-body-subtle flex items-center gap-2" }, [
          icon("info"),
          "Your original settings are saved before each change, so you can restore them. Changes take effect the next time you sign in.",
        ]),
      );
      return;
    }
    panel.replaceChildren(
      createCard({
        title: active.label,
        children: el("p", { class: "m-0", text: `${active.label} will be added in a later release. Nothing is hidden or changed in the meantime.` }),
      }),
    );
  }

  function renderTabs() {
    tabs.replaceChildren(
      ...TABS.map((tab, index) => {
        const active = tab.id === state.tab;
        const choose = () => {
          if (tab.link) {
            window.location.hash = `#/${tab.link}`;
            return;
          }
          state.tab = tab.id;
          renderTabs();
          renderPanel();
          document.getElementById(`startup-tab-${tab.id}`)?.focus();
        };
        return el(
          "button",
          {
            type: "button",
            role: "tab",
            id: `startup-tab-${tab.id}`,
            "aria-selected": String(active),
            "aria-controls": "startup-panel",
            tabindex: active ? "0" : "-1",
            class:
              "flex items-center gap-2 min-h-10 px-4 py-2 -mb-px border-b-2 border-transparent text-heading cursor-pointer hover:bg-nav-hover aria-selected:border-brand aria-selected:text-fg-brand",
            onClick: choose,
            onKeydown: (event) => {
              const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
              if (step === 0) return;
              event.preventDefault();
              const next = TABS[(index + step + TABS.length) % TABS.length];
              if (next.link) return;
              state.tab = next.id;
              renderTabs();
              renderPanel();
              document.getElementById(`startup-tab-${next.id}`)?.focus();
            },
          },
          [tab.label, tab.soon ? createBadge("Soon") : null],
        );
      }),
    );
  }

  try {
    await reload();
  } catch (error) {
    root.append(createCard({ title: "Startup", children: el("p", { text: error?.message ?? "The startup list could not be read." }) }));
    return root;
  }
  renderTabs();
  renderPanel();
  root.append(tabs, panel);
  return root;
}
