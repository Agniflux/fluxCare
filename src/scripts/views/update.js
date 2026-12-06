import { confirmDialog, createBadge, createButton, createCard, createNotice, createSearch, el, emptyState, infoCaption, pageHeader, toast } from "../components.js";
import { cancelRepair, listDrivers, listSoftwareUpdates, onProgress, openWindowsTool, updateSoftware } from "../ipc.js";
import { driverCountText, filterUpdates, groupDrivers, sourceLabel, updateCountText, updateOutcome } from "../update-model.js";

// Update page: apps with a newer version, found by Windows' own package manager
// (winget). Nothing is checked until the user presses Check, and nothing is
// installed until they confirm one app.

export async function renderUpdate() {
  const root = el("div", { class: "flex flex-col gap-4 max-w-[1000px]" }, [
    pageHeader("Update", "See which apps have a newer version and update the ones you choose. Checking and updating use the internet, through Windows' package manager."),
  ]);
  const state = { items: null, available: true, query: "", busy: false, running: null };
  const status = el("p", { class: "m-0 text-caption text-body-subtle", role: "status", "aria-live": "polite" });
  const controls = el("div", { class: "flex flex-wrap items-end gap-3" });
  const list = el("div", { class: "flex flex-col gap-2" });
  const search = createSearch({ label: "Search apps", placeholder: "Search apps" });
  search.input.addEventListener("input", () => {
    state.query = search.input.value;
    renderList();
  });

  function renderControls() {
    // replaceChildren() would print a null argument as the text "null", so drop empty slots.
    controls.replaceChildren(
      ...[
        createButton({ label: state.items ? "Check again" : "Check for updates", iconName: "refresh-cw", disabled: state.busy, onClick: check }),
        state.running ? createButton({ label: "Stop", variant: "secondary", iconName: "x", onClick: () => cancelRepair() }) : null,
        state.items?.length ? search.element : null,
      ].filter(Boolean),
    );
  }

  async function check() {
    state.busy = true;
    status.textContent = "Checking. This contacts the package sources through winget.";
    renderControls();
    try {
      const result = await listSoftwareUpdates();
      state.available = result.available;
      state.items = result.items;
      status.textContent = "";
    } catch (error) {
      status.textContent = "";
      toast(error?.message ?? "The check failed.", "error");
    }
    state.busy = false;
    renderControls();
    renderList();
  }

  async function update(item) {
    const ok = await confirmDialog({
      title: `Update ${item.name}?`,
      message: `${item.version} will be replaced by ${item.available}, downloaded by Windows' package manager from ${sourceLabel(item.source)}. By continuing you accept that package's licence terms. Close the app first if it is open.`,
      confirmLabel: "Update",
    });
    if (!ok) return;
    state.busy = true;
    state.running = item.id;
    renderControls();
    renderList();
    const stop = await onProgress((p) => {
      if (p.task === "update" && p.label.trim()) status.textContent = p.label.trim().slice(0, 160);
    });
    try {
      const result = await updateSoftware(item.id);
      const outcome = updateOutcome(result, item.name);
      toast(outcome.message, outcome.tone);
    } catch (error) {
      toast(error?.message ?? "The update could not run.", "error");
    } finally {
      stop();
      status.textContent = "";
      state.busy = false;
      state.running = null;
    }
    await check();
  }

  function renderList() {
    if (!state.items) {
      list.replaceChildren();
      return;
    }
    if (!state.available) {
      list.replaceChildren(emptyState({ iconName: "info", title: "Windows Package Manager is not installed", message: "winget comes with App Installer from the Microsoft Store. Install or update it, then check again." }));
      return;
    }
    const shown = filterUpdates(state.items, state.query);
    if (state.items.length === 0) {
      list.replaceChildren(emptyState({ iconName: "check", title: "Up to date", message: updateCountText(0) }));
      return;
    }
    list.replaceChildren(
      el("p", { class: "m-0 text-body-subtle", text: updateCountText(state.items.length) }),
      el("ul", { class: "m-0 p-0 list-none border border-default rounded-md bg-page" },
        shown.map((u) => el("li", { class: "flex flex-col gap-2 min-[560px]:flex-row min-[560px]:items-center min-[560px]:justify-between min-[560px]:gap-4 px-3 py-2 border-t border-default first:border-t-0" }, [
          el("div", { class: "flex flex-col min-w-0" }, [
            el("span", { class: "text-heading break-words min-[560px]:truncate", text: u.name, title: u.id }),
            el("span", { class: "text-caption text-body-subtle", text: `${u.version} → ${u.available}` }),
          ]),
          el("div", { class: "flex items-center gap-3 shrink-0" }, [
            createBadge(sourceLabel(u.source)),
            createButton({ label: state.running === u.id ? "Updating" : "Update", variant: "secondary", iconName: "refresh-cw", disabled: state.busy, onClick: () => update(u) }),
          ]),
        ]))),
    );
  }

  // Drivers: a read-only list. Updates are left to Windows Update and the maker.
  const driverState = { list: null, query: "" };
  const driverBody = el("div", { class: "flex flex-col gap-2" });
  const driverSearch = createSearch({ label: "Search drivers", placeholder: "Search drivers" });
  driverSearch.input.addEventListener("input", () => {
    driverState.query = driverSearch.input.value;
    renderDrivers();
  });
  async function showDrivers() {
    try {
      driverState.list = await listDrivers();
      renderDrivers();
    } catch (error) {
      toast(error?.message ?? "The drivers could not be listed.", "error");
    }
  }
  function openTool(tool) {
    openWindowsTool(tool).catch((error) => toast(error?.message ?? "Windows could not open that.", "error"));
  }
  function renderDrivers() {
    if (!driverState.list) {
      driverBody.replaceChildren();
      return;
    }
    const groups = groupDrivers(driverState.list, driverState.query);
    driverBody.replaceChildren(
      ...[
        el("div", { class: "flex flex-wrap items-center gap-3" }, [
          el("p", { class: "m-0 text-body-subtle", text: driverCountText(driverState.list.length) }),
          driverSearch.element,
        ]),
        ...groups.map((g) =>
          el("div", { class: "flex flex-col gap-1" }, [
            el("h3", { class: "text-heading m-0", text: `${g.className} (${g.items.length})` }),
            el("ul", { class: "m-0 p-0 list-none border border-default rounded-md bg-page" },
              g.items.map((d) => el("li", { class: "flex flex-col px-3 py-2 border-t border-default first:border-t-0" }, [
                el("span", { class: "text-heading break-words", text: d.name }),
                el("span", { class: "text-caption text-body-subtle", text: `${d.provider ?? "Unknown maker"} · version ${d.version}${d.date ? ` · ${d.date}` : ""}` }),
              ]))),
          ])),
      ],
    );
  }
  const driversCard = createCard({
    title: "Drivers",
    children: [
      el("p", { class: "m-0 text-body-subtle", text: "Lists the drivers Windows has loaded for your devices. fluxCare never installs, replaces or removes a driver: new versions come from Windows Update or the device maker." }),
      el("div", { class: "flex flex-wrap items-center gap-3" }, [
        createButton({ label: "Show installed drivers", iconName: "search", onClick: showDrivers }),
        createButton({ label: "Open Windows Update", variant: "secondary", iconName: "external-link", onClick: () => openTool("windows_update") }),
        createButton({ label: "Open Device Manager", variant: "secondary", iconName: "external-link", onClick: () => openTool("device_manager") }),
      ]),
      driverBody,
    ],
  });

  root.append(
    createNotice({ title: "Nothing is checked until you press the button", message: "fluxCare itself makes no network connection. Windows' package manager does, only for the check and for the app you choose." }),
    createCard({ title: "App updates", children: [controls, status, list] }),
    driversCard,
    infoCaption("Updates run with your normal rights. An app that needs administrator rights will ask Windows for them. Drivers are only listed: Windows Update handles driver updates."),
  );
  renderControls();
  return root;
}
