import {
  confirmDialog,
  createBadge,
  createButton,
  createCard,
  createCheckbox,
  createMeter,
  createNotice,
  createSelect,
  el,
  factList,
  formDialog,
  infoCaption,
  pageHeader,
  toast,
} from "../components.js";
import { formatBytes } from "../format.js";
import {
  cancelRepair,
  clearEventLogs,
  deleteSavedCredentials,
  listSavedCredentials,
  getRepairOverview,
  onProgress,
  openWindowsTool,
  restartAsAdministrator,
  runRepairTool,
  wipeFreeSpace,
} from "../ipc.js";
import {
  CLEAR_WORD,
  DELETE_WORD,
  EVENT_LOGS,
  REPAIR_TOOLS,
  driveName,
  trimDrives,
  updateLines,
  verdictText,
  wipeAmount,
  typedMatches,
  wipeConfirmMatches,
} from "../repair-model.js";

// Repair page: Windows' own tools (SFC, DISM, DNS, TRIM), Windows Update status
// and a free-space wipe. Every action starts only from a button here, after a
// confirmation. The page never supplies a program or an argument.

export async function renderRepair() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px] min-[1440px]:max-w-[1280px] min-[1920px]:max-w-[1600px]" }, [
    pageHeader("Repair", "Windows' own maintenance tools. Each one starts only when you press its button."),
  ]);

  let overview;
  try {
    overview = await getRepairOverview();
  } catch (error) {
    root.append(createCard({ title: "Repair", children: el("p", { text: error?.message ?? "The Repair page could not load." }) }));
    return root;
  }

  const state = { busy: false, trimDrive: trimDrives(overview.drives)[0]?.letter ?? null, wipeDrive: overview.drives[0]?.letter ?? null };
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const meter = createMeter({ label: "Progress", percent: null, text: "" });
  const progress = el("div", { class: "hidden flex flex-col gap-2" }, [meter.element, status]);
  const results = el("div", { class: "flex flex-col gap-3" });
  const buttons = [];

  function setBusy(busy) {
    state.busy = busy;
    for (const b of buttons) b.disabled = busy;
    progress.classList.toggle("hidden", !busy);
    stopRow.classList.toggle("hidden", !busy);
  }

  const stopRow = el("div", { class: "hidden" }, createButton({ label: "Stop", variant: "secondary", iconName: "x", onClick: () => cancelRepair() }));

  function showResult(label, result) {
    const text = verdictText(result.verdict, label);
    const lines = [
      el("div", { class: "flex items-center gap-2" }, [
        createBadge(text.tone === "success" ? "OK" : text.tone === "neutral" ? "Stopped" : "Attention", text.tone === "success" ? "info" : text.tone === "neutral" ? "neutral" : "warning"),
        el("span", { class: "text-heading", text: text.title }),
      ]),
      text.message ? el("p", { class: "m-0 text-body-subtle", text: text.message }) : null,
      result.tail?.length
        ? el("pre", { class: "m-0 p-3 text-caption bg-page border border-default rounded-md overflow-auto max-h-48 whitespace-pre-wrap", text: result.tail.join("\n") })
        : null,
      result.log_path ? el("p", { class: "m-0 text-caption text-body-subtle break-all", text: `Log: ${result.log_path}` }) : null,
    ];
    results.prepend(el("div", { class: "flex flex-col gap-2 p-3 bg-tint border border-default rounded-md" }, lines));
  }

  async function withProgress(task, work) {
    setBusy(true);
    meter.update(null, "", "Starting");
    status.textContent = "Working. This can take a while. You can stop it.";
    const stop = await onProgress((p) => {
      if (p.task !== task) return;
      const percent = p.total > 0 ? Math.min(100, Math.round((p.done / p.total) * 100)) : null;
      meter.update(percent, percent == null ? "" : `${percent}%`);
      if (p.label) status.textContent = p.label;
    });
    try {
      return await work();
    } finally {
      stop();
      status.textContent = "";
      setBusy(false);
    }
  }

  async function runTool(tool, drive = null, label = tool.label) {
    const ok = await confirmDialog({
      title: `${label}?`,
      message: `${tool.detail} It can take ${tool.minutes}. You can stop it at any time.`,
      confirmLabel: "Start",
    });
    if (!ok) return;
    try {
      const result = await withProgress("repair", () => runRepairTool(tool.id, drive));
      showResult(label, result);
    } catch (error) {
      toast(error?.message ?? "The tool could not run.", "error");
    }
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

  function toolRow(tool) {
    const needsAdmin = tool.admin && !overview.elevated;
    const button = createButton({ label: "Start", variant: "secondary", iconName: "play", disabled: needsAdmin, onClick: () => runTool(tool) });
    buttons.push(button);
    return el("li", { class: "flex items-center justify-between gap-4 py-3 border-t border-default first:border-t-0" }, [
      el("div", { class: "flex flex-col min-w-0" }, [
        el("span", { class: "text-heading", text: tool.label }),
        el("span", { class: "text-caption text-body-subtle", text: needsAdmin ? `${tool.detail} Needs administrator rights.` : tool.detail }),
      ]),
      button,
    ]);
  }

  if (!overview.elevated) {
    const bar = el("div", { class: "flex flex-wrap items-center justify-between gap-3" }, [
      createNotice({ title: "Most tools need administrator rights", message: "Restart fluxCare as administrator to use them. The quick image check works without." }),
      createButton({ label: "Restart as administrator", variant: "secondary", iconName: "shield", onClick: elevate }),
    ]);
    root.append(bar);
  }

  root.append(
    createCard({
      title: "Windows tools",
      children: el("ul", { class: "m-0 p-0 list-none flex flex-col" }, REPAIR_TOOLS.map(toolRow)),
    }),
  );

  // SSD TRIM, only for solid-state drives.
  const ssds = trimDrives(overview.drives);
  const trimCard = (() => {
    if (ssds.length === 0) {
      return createCard({ title: "Optimize SSD (TRIM)", children: el("p", { class: "m-0 text-body-subtle", text: "No solid-state drive was found. TRIM is only offered for SSDs." }) });
    }
    const select = createSelect({
      label: "Drive",
      id: "trim-drive",
      options: ssds.map((d) => ({ value: d.letter, text: driveName(d) })),
      value: state.trimDrive,
    });
    select.select.addEventListener("change", () => { state.trimDrive = select.select.value; });
    const button = createButton({
      label: "Start",
      variant: "secondary",
      iconName: "play",
      disabled: !overview.elevated,
      onClick: () => runTool({ id: "trim", detail: "Tells the SSD which blocks are free so it can tidy itself.", minutes: "a few minutes" }, state.trimDrive, `TRIM on ${state.trimDrive}:`),
    });
    buttons.push(button);
    return createCard({
      title: "Optimize SSD (TRIM)",
      children: [
        el("p", { class: "m-0 text-body-subtle", text: overview.elevated ? "Sends Windows' own TRIM command to a solid-state drive." : "Sends Windows' own TRIM command to a solid-state drive. Needs administrator rights." }),
        el("div", { class: "flex items-end gap-3" }, [select.element, button]),
      ],
    });
  })();
  root.append(trimCard);

  // Windows Update status (read-only).
  const openUpdate = createButton({
    label: "Open Windows Update",
    variant: "secondary",
    iconName: "external-link",
    onClick: () => openWindowsTool("windows_update").catch((e) => toast(e?.message ?? "Windows Update could not be opened.", "error")),
  });
  root.append(
    createCard({
      title: "Windows Update",
      children: [factList(updateLines(overview.update)), el("div", {}, openUpdate)],
    }),
  );

  // Free-space wipe.
  const wipeCard = (() => {
    const driveSelect = createSelect({
      label: "Drive",
      id: "wipe-drive",
      options: overview.drives.map((d) => ({ value: d.letter, text: `${driveName(d)} (${formatBytes(d.free_bytes)} free)${d.ssd ? " · SSD" : ""}` })),
      value: state.wipeDrive,
      width: "w-72 max-w-full",
    });
    driveSelect.select.addEventListener("change", () => { state.wipeDrive = driveSelect.select.value; });
    const button = createButton({ label: "Wipe free space", variant: "danger", iconName: "trash-2", onClick: wipe });
    buttons.push(button);
    async function wipe() {
      const drive = overview.drives.find((d) => d.letter === state.wipeDrive);
      if (!drive) return;
      const amount = wipeAmount(drive);
      if (amount === 0) {
        toast("There is not enough free space to wipe safely.", "info");
        return;
      }
      const input = el("input", {
        type: "text",
        class: "w-full px-3 py-2 border border-default rounded-md bg-page text-heading",
        "aria-label": "Type WIPE to confirm",
        autocomplete: "off",
      });
      const ssdNote = drive.ssd
        ? " This drive is an SSD: a wipe adds wear and may not reach every block, so it is rarely worth it there."
        : "";
      const content = el("div", { class: "flex flex-col gap-2" }, [
        el("p", { class: "m-0 text-body-subtle", text: `It writes about ${formatBytes(amount)} of zeros into ${drive.letter}: so deleted files cannot be recovered, then removes them. It can take hours, and a reserve of free space is always left.${ssdNote}` }),
        el("label", { class: "text-caption text-body-subtle", text: "Type WIPE to confirm" }),
        input,
      ]);
      const ok = await formDialog({
        title: `Wipe free space on ${drive.letter}:?`,
        message: "Your files are not touched.",
        content,
        confirmLabel: "Start wipe",
        isValid: () => {
          if (wipeConfirmMatches(input.value)) return true;
          toast("Type WIPE to confirm.", "error");
          return false;
        },
      });
      if (!ok) return;
      try {
        const result = await withProgress("wipe", () => wipeFreeSpace(drive.letter, input.value));
        results.prepend(
          el("div", { class: "flex flex-col gap-1 p-3 bg-tint border border-default rounded-md" }, [
            el("span", { class: "text-heading", text: result.cancelled ? "Free-space wipe: stopped" : "Free-space wipe: done" }),
            el("span", { class: "text-body-subtle", text: `${formatBytes(result.written_bytes)} written and removed again.` }),
          ]),
        );
      } catch (error) {
        toast(error?.message ?? "The wipe could not run.", "error");
      }
    }
    return createCard({
      title: "Wipe free space",
      children: [
        el("p", { class: "m-0 text-body-subtle", text: "Overwrites the empty part of a drive so deleted files cannot be recovered. Slow, and not needed on most PCs." }),
        el("div", { class: "flex flex-wrap items-end gap-3" }, [driveSelect.element, button]),
      ],
    });
  })();
  // Typed confirmation for tools that cannot be undone. Resolves to the typed text, or null.
  async function typedConfirm({ title, intro, word, confirmLabel }) {
    const input = el("input", {
      type: "text",
      class: "w-full px-3 py-2 border border-default rounded-md bg-page text-heading",
      "aria-label": `Type ${word} to confirm`,
      autocomplete: "off",
    });
    const ok = await formDialog({
      title,
      content: el("div", { class: "flex flex-col gap-2" }, [
        el("p", { class: "m-0 text-body-subtle", text: intro }),
        el("label", { class: "text-caption text-body-subtle", text: `Type ${word} to confirm` }),
        input,
      ]),
      confirmLabel,
      isValid: () => {
        if (typedMatches(input.value, word)) return true;
        toast(`Type ${word} to confirm.`, "error");
        return false;
      },
    });
    return ok ? input.value : null;
  }

  // Event logs.
  const pickedLogs = new Set();
  const clearButton = createButton({ label: "Clear selected logs", variant: "danger", iconName: "trash-2", disabled: !overview.elevated, onClick: clearLogs });
  buttons.push(clearButton);
  async function clearLogs() {
    if (pickedLogs.size === 0) {
      toast("Choose at least one log.", "info");
      return;
    }
    const typed = await typedConfirm({
      title: "Clear event logs?",
      intro: `This permanently empties ${[...pickedLogs].join(", ")}. Windows keeps these messages to help find the cause of problems, and they cannot be brought back.`,
      word: CLEAR_WORD,
      confirmLabel: "Clear",
    });
    if (!typed) return;
    try {
      const result = await clearEventLogs([...pickedLogs], typed);
      toast(result.failed.length ? `${result.done} cleared, ${result.failed.join(", ")} could not be cleared.` : `${result.done} log${result.done === 1 ? "" : "s"} cleared.`, result.failed.length ? "info" : "success");
    } catch (error) {
      toast(error?.message ?? "The logs could not be cleared.", "error");
    }
  }
  const logsCard = createCard({
    title: "Clear event logs",
    children: [
      el("p", { class: "m-0 text-body-subtle", text: overview.elevated ? "Empties Windows' own message logs. It cannot be undone." : "Empties Windows' own message logs. It cannot be undone. Needs administrator rights." }),
      ...EVENT_LOGS.map((log) => el("div", { class: "flex flex-col" }, [
        createCheckbox({ label: log.label, onChange: (on) => (on ? pickedLogs.add(log.id) : pickedLogs.delete(log.id)) }).element,
        el("span", { class: "ps-6 text-caption text-body-subtle", text: log.detail }),
      ])),
      el("div", {}, clearButton),
    ],
  });

  // Saved credentials: names only, never passwords.
  const credState = { list: null, picked: new Set() };
  const credBody = el("div", { class: "flex flex-col gap-2" });
  async function showCredentials() {
    try {
      credState.list = await listSavedCredentials();
      credState.picked = new Set();
      renderCredentials();
    } catch (error) {
      toast(error?.message ?? "The list could not be read.", "error");
    }
  }
  async function deleteCredentials() {
    if (credState.picked.size === 0) {
      toast("Choose at least one entry.", "info");
      return;
    }
    const typed = await typedConfirm({
      title: "Delete saved credentials?",
      intro: `${credState.picked.size} saved sign-in${credState.picked.size === 1 ? "" : "s"} will be deleted from Windows. Programs that used them will ask you to sign in again. This cannot be undone.`,
      word: DELETE_WORD,
      confirmLabel: "Delete",
    });
    if (!typed) return;
    try {
      const result = await deleteSavedCredentials([...credState.picked], typed);
      toast(result.failed.length ? `${result.done} deleted, ${result.failed.length} could not be deleted.` : `${result.done} deleted.`, result.failed.length ? "info" : "success");
      await showCredentials();
    } catch (error) {
      toast(error?.message ?? "The entries could not be deleted.", "error");
    }
  }
  function renderCredentials() {
    if (!credState.list) {
      credBody.replaceChildren();
      return;
    }
    if (credState.list.length === 0) {
      credBody.replaceChildren(el("p", { class: "m-0 text-body-subtle", text: "No saved credentials were found." }));
      return;
    }
    credBody.replaceChildren(
      el("ul", { class: "m-0 p-0 list-none border border-default rounded-md bg-page max-h-[40vh] overflow-auto" },
        credState.list.map((c) => el("li", { class: "flex items-start gap-3 px-3 py-2 border-t border-default first:border-t-0" }, [
          createCheckbox({ checked: credState.picked.has(c.id), onChange: (on) => (on ? credState.picked.add(c.id) : credState.picked.delete(c.id)) }).element,
          el("div", { class: "flex flex-col min-w-0" }, [
            el("span", { class: "text-heading break-all", text: c.target }),
            el("span", { class: "text-caption text-body-subtle", text: c.user ? `${c.kind} · ${c.user}` : c.kind }),
          ]),
        ]))),
      createButton({ label: "Delete selected", variant: "danger", iconName: "trash-2", onClick: deleteCredentials }),
    );
  }
  const credCard = createCard({
    title: "Saved credentials",
    children: [
      el("p", { class: "m-0 text-body-subtle", text: "Shows the names of sign-ins Windows has saved for programs and network places. Passwords are never read or shown." }),
      el("div", {}, createButton({ label: "Show saved credentials", variant: "secondary", iconName: "search", onClick: showCredentials })),
      credBody,
    ],
  });

  root.append(wipeCard, logsCard, credCard, progress, stopRow, results);
  root.append(infoCaption("fluxCare runs Windows' own programs from the System32 folder with fixed options. Logs are kept on this PC only."));
  return root;
}
