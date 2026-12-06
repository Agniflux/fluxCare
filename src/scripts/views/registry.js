import {
  confirmDialog,
  createBadge,
  createButton,
  createCard,
  createCheckbox,
  createNotice,
  el,
  emptyState,
  formDialog,
  infoCaption,
  pageHeader,
  riskBadge,
  toast,
} from "../components.js";
import { cleanRegistry, listRegistryBackups, restartAsAdministrator, restoreRegistryBackup, scanRegistry } from "../ipc.js";
import {
  REGISTRY_CHECKS,
  REGISTRY_CONFIRM_WORD,
  countText,
  defaultRegistrySelection,
  groupChecks,
  groupItems,
  keyText,
  resultText,
  typedConfirmMatches,
} from "../registry-model.js";

// Registry page: scan for entries that point at missing files, preview every
// key, back up first, remove only what the user ticked, and restore a backup.
// Nothing runs by itself and no speed-up is claimed.

function formatWhen(unixText) {
  const n = Number(unixText);
  return Number.isFinite(n) ? new Date(n * 1000).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" }) : unixText;
}

export async function renderRegistry() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px]" }, [
    pageHeader("Registry", "Find registry entries that point at files that no longer exist. Nothing is changed until you approve it, and a backup is made first."),
  ]);

  const state = {
    checks: defaultRegistrySelection(),
    items: null,
    picked: new Set(),
    elevated: false,
    busy: false,
    backups: [],
  };
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const checksBox = el("div", { class: "flex flex-col gap-4" });
  const controls = el("div", { class: "flex flex-wrap items-center gap-3" });
  const results = el("div", { class: "flex flex-col gap-3" });
  const backupsBox = el("div", { class: "flex flex-col" });

  function renderChecks() {
    checksBox.replaceChildren(
      ...groupChecks().map((group) =>
        el("div", { class: "flex flex-col gap-2" }, [
          el("h3", { class: "text-heading m-0", text: group.area }),
          ...group.checks.map((check) => {
            const box = createCheckbox({
              label: check.name,
              checked: state.checks.has(check.id),
              disabled: !check.ready || state.busy,
              onChange: (on) => {
                if (on) state.checks.add(check.id);
                else state.checks.delete(check.id);
                renderControls();
              },
            });
            return el("div", { class: "flex flex-col gap-0.5 ps-1" }, [
              el("div", { class: "flex flex-wrap items-center gap-2" }, [
                box.element,
                check.risk !== "low" ? riskBadge(`${check.risk === "high" ? "High" : "Medium"} risk`) : null,
                check.ready ? null : createBadge("Not available yet"),
              ]),
              el("span", { class: "ps-6 text-caption text-body-subtle", text: check.description }),
            ]);
          }),
        ]),
      ),
    );
  }

  function renderControls() {
    controls.replaceChildren(
      createButton({
        label: "Scan",
        iconName: "search",
        disabled: state.busy || state.checks.size === 0,
        onClick: scan,
      }),
      state.items && state.picked.size > 0
        ? createButton({ label: `Remove ${countText(state.picked.size)}`, variant: "danger", iconName: "trash-2", disabled: state.busy, onClick: remove })
        : null,
    );
  }

  async function scan() {
    state.busy = true;
    status.textContent = "Scanning. Nothing is changed.";
    renderChecks();
    renderControls();
    try {
      const scanned = await scanRegistry([...state.checks]);
      state.items = scanned.items;
      state.elevated = scanned.elevated;
      state.picked = new Set();
      status.textContent = "";
    } catch (error) {
      status.textContent = "";
      toast(error?.message ?? "The scan failed.", "error");
    }
    state.busy = false;
    renderChecks();
    renderControls();
    renderResults();
  }

  function renderResults() {
    if (!state.items) {
      results.replaceChildren();
      return;
    }
    if (state.items.length === 0) {
      results.replaceChildren(emptyState({ iconName: "check", title: "Nothing found", message: "None of the chosen checks found an entry that points at a missing file." }));
      return;
    }
    const groups = groupItems(state.items).map(({ check, items }) => {
      const ids = items.map((i) => i.id);
      const all = createCheckbox({
        label: `${check.name} (${items.length})`,
        checked: ids.every((id) => state.picked.has(id)),
        onChange: (on) => {
          for (const id of ids) (on ? state.picked.add(id) : state.picked.delete(id));
          renderResults();
          renderControls();
        },
      });
      const rows = items.map((item) => {
        const box = createCheckbox({
          checked: state.picked.has(item.id),
          onChange: (on) => {
            if (on) state.picked.add(item.id);
            else state.picked.delete(item.id);
            renderResults();
            renderControls();
          },
        });
        return el("li", { class: "flex items-start gap-3 px-3 py-2 border-t border-default" }, [
          box.element,
          el("div", { class: "flex flex-col min-w-0" }, [
            el("span", { class: "text-heading break-all", text: item.name }),
            el("span", { class: "text-caption text-body-subtle break-all", text: keyText(item) }),
            el("span", { class: "text-caption text-body-subtle break-all", text: `Missing: ${item.missing}` }),
            item.needs_admin && !state.elevated ? el("span", { class: "text-caption text-body-subtle", text: "Needs administrator rights to remove." }) : null,
          ]),
        ]);
      });
      return createCard({
        children: [
          all.element,
          el("ul", { class: "m-0 p-0 list-none border border-default rounded-md bg-page max-h-[40vh] overflow-auto" }, rows),
        ],
      });
    });
    results.replaceChildren(
      el("p", { class: "m-0 text-body-subtle", text: `${countText(state.items.length)} found. Tick the ones to remove. Each key is backed up first.` }),
      ...groups,
    );
  }

  async function remove() {
    const ids = [...state.picked];
    if (ids.length === 0) return;
    const input = el("input", {
      type: "text",
      class: "w-full px-3 py-2 border border-default rounded-md bg-page text-heading",
      "aria-label": `Type ${REGISTRY_CONFIRM_WORD} to confirm`,
      autocomplete: "off",
    });
    const content = el("div", { class: "flex flex-col gap-2" }, [
      el("p", { class: "m-0 text-body-subtle", text: `${countText(ids.length)} will be removed from the registry. fluxCare saves a backup of each key first, and you can restore it from the list below.` }),
      el("label", { class: "text-caption text-body-subtle", text: `Type ${REGISTRY_CONFIRM_WORD} to confirm` }),
      input,
    ]);
    const ok = await formDialog({
      title: "Remove registry entries?",
      content,
      confirmLabel: "Remove",
      isValid: () => {
        if (typedConfirmMatches(input.value)) return true;
        toast(`Type ${REGISTRY_CONFIRM_WORD} to confirm.`, "error");
        return false;
      },
    });
    if (!ok) return;
    state.busy = true;
    status.textContent = "Backing up and removing.";
    renderChecks();
    renderControls();
    try {
      const result = await cleanRegistry(ids, input.value);
      toast(resultText(result), result.failed.length > 0 ? "info" : "success");
      await loadBackups();
      state.busy = false;
      await scan();
      return;
    } catch (error) {
      toast(error?.message ?? "The entries could not be removed.", "error");
    }
    status.textContent = "";
    state.busy = false;
    renderChecks();
    renderControls();
  }

  async function restore(backup) {
    const ok = await confirmDialog({
      title: "Restore this backup?",
      message: `This puts back ${countText(backup.items)} saved on ${formatWhen(backup.id)}. Nothing is removed. Restoring into protected places needs administrator rights.`,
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
    renderBackups();
  }

  function renderBackups() {
    if (state.backups.length === 0) {
      backupsBox.replaceChildren(el("p", { class: "m-0 text-body-subtle", text: "No backups yet. One is made every time you remove entries." }));
      return;
    }
    backupsBox.replaceChildren(
      ...state.backups.map((b) =>
        el("div", { class: "flex items-center justify-between gap-4 py-2 border-t border-default first:border-t-0" }, [
          el("div", { class: "flex flex-col min-w-0" }, [
            el("span", { class: "text-heading", text: `${formatWhen(b.id)} · ${countText(b.items)}` }),
            el("span", { class: "text-caption text-body-subtle truncate", text: b.names.join(", ") }),
          ]),
          createButton({ label: "Restore", variant: "secondary", iconName: "rotate-ccw", onClick: () => restore(b) }),
        ]),
      ),
    );
  }

  async function elevate() {
    const ok = await confirmDialog({
      title: "Restart with administrator rights?",
      message: "fluxCare will close and start again. Windows asks you to allow it. Nothing is changed on your PC by this.",
      confirmLabel: "Restart",
    });
    if (!ok) return;
    try {
      await restartAsAdministrator();
    } catch (error) {
      toast(error?.message ?? "fluxCare could not restart with administrator rights.", "error");
    }
  }

  root.append(
    createNotice({
      title: "A cleaner registry does not make a PC faster",
      message: "Stale entries are harmless. Use this only to tidy entries you can see. Choose what to look for, scan, and read every entry before removing it.",
    }),
    createCard({ title: "What to look for", children: [checksBox, controls, status] }),
    results,
    createCard({ title: "Backups", children: backupsBox }),
    createButton({ label: "Restart as administrator", variant: "secondary", iconName: "shield", onClick: elevate }),
    infoCaption(`fluxCare only looks at ${REGISTRY_CHECKS.filter((c) => c.ready).length} fixed places in the registry, keeps the last 20 backups, and never runs this by itself or on a schedule.`),
  );

  renderChecks();
  renderControls();
  await loadBackups();
  return root;
}
