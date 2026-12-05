// Small DOM builders for reusable UI. No innerHTML anywhere: text is always
// set with textContent so nothing from the backend or a file name can inject markup.

export function el(tag, props = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value == null || value === false) continue;
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on") && typeof value === "function") {
      node.addEventListener(key.slice(2).toLowerCase(), value);
    } else if (value === true) node.setAttribute(key, "");
    else node.setAttribute(key, String(value));
  }
  for (const child of [].concat(children)) {
    if (child == null) continue;
    node.append(child);
  }
  return node;
}

export function icon(name) {
  const node = el("span", { class: "icon", "aria-hidden": "true" });
  const url = `url("assets/icons/${name}.svg")`;
  node.style.webkitMaskImage = url;
  node.style.maskImage = url;
  return node;
}

export function createButton({ label, variant = "primary", iconName, onClick, disabled = false }) {
  return el(
    "button",
    { class: `btn btn-${variant}`, type: "button", onClick, disabled },
    [iconName ? icon(iconName) : null, label],
  );
}

export function createBadge(text, tone = "neutral") {
  return el("span", { class: tone === "info" ? "badge badge-info" : "badge", text });
}

export function createCard({ title, children = [] }) {
  return el("section", { class: "card" }, [
    title ? el("h2", { class: "card-title", text: title }) : null,
    ...[].concat(children),
  ]);
}

export function pageHeader(title, description) {
  return el("header", { class: "page-header" }, [
    el("h1", { text: title }),
    description ? el("p", { text: description }) : null,
  ]);
}

export function emptyState({ iconName, title, message }) {
  return el("div", { class: "empty-state" }, [
    iconName ? icon(iconName) : null,
    el("h2", { text: title }),
    el("p", { text: message }),
  ]);
}

export function factList(entries) {
  const list = el("dl", { class: "facts" });
  for (const [term, value] of entries) {
    list.append(el("dt", { text: term }), el("dd", { text: value }));
  }
  return list;
}

/**
 * A horizontal meter. The value is always also shown as text, so the bar is
 * never the only way to read it. `update(percent, text)` refreshes it.
 */
export function createMeter({ label, percent = null, text = "" }) {
  const fill = el("div", { class: "meter-fill" });
  const track = el("div", { class: "meter-track" }, fill);
  const value = el("span", { class: "meter-value" });
  const bar = el("div", { class: "meter", role: "meter", "aria-label": label, "aria-valuemin": "0", "aria-valuemax": "100" }, [
    el("div", { class: "meter-head" }, [el("span", { class: "meter-label", text: label }), value]),
    track,
  ]);
  const update = (nextPercent, nextText) => {
    const known = Number.isFinite(nextPercent);
    const clamped = known ? Math.min(100, Math.max(0, nextPercent)) : 0;
    fill.style.width = `${clamped}%`;
    value.textContent = nextText;
    if (known) bar.setAttribute("aria-valuenow", String(Math.round(clamped)));
    else bar.removeAttribute("aria-valuenow");
    bar.setAttribute("aria-valuetext", nextText);
  };
  update(percent, text);
  return { element: bar, update };
}

const TOAST_ICONS = { error: "circle-alert", success: "check", info: "info" };
const TOAST_LABELS = { error: "Error", success: "Done", info: "Notice" };

/** Shows a toast. Tone is conveyed by icon and label, not colour alone. */
export function toast(message, tone = "info", timeoutMs = 6000) {
  const host = document.getElementById("toasts");
  if (!host) return;
  const node = el("div", { class: `toast toast-${tone}`, role: tone === "error" ? "alert" : "status" }, [
    icon(TOAST_ICONS[tone] ?? "info"),
    el("div", {}, [
      el("div", { class: "toast-label", text: TOAST_LABELS[tone] ?? "Notice" }),
      el("div", { text: message }),
    ]),
  ]);
  host.append(node);
  setTimeout(() => node.remove(), timeoutMs);
}

/**
 * Plain confirmation step. Resolves true only if the user explicitly confirms.
 * Escape, the backdrop and Cancel all resolve false.
 */
export function confirmDialog({ title, message, confirmLabel = "Confirm", cancelLabel = "Cancel", destructive = false }) {
  return new Promise((resolve) => {
    const dialog = el("dialog", { class: "dialog", "aria-labelledby": "dialog-title" });
    const finish = (result) => {
      dialog.close();
      dialog.remove();
      resolve(result);
    };
    dialog.append(
      el("h2", { id: "dialog-title", text: title }),
      el("p", { text: message }),
      el("div", { class: "dialog-actions" }, [
        createButton({ label: cancelLabel, variant: "secondary", onClick: () => finish(false) }),
        createButton({ label: confirmLabel, variant: destructive ? "danger" : "primary", onClick: () => finish(true) }),
      ]),
    );
    dialog.addEventListener("cancel", (event) => {
      event.preventDefault();
      finish(false);
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}
