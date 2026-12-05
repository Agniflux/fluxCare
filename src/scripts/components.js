// Small DOM builders for reusable UI. No innerHTML anywhere: text is always
// set with textContent so nothing from the backend or a file name can inject markup.
//
// Styling: Tailwind utility classes following Flowbite component patterns, with
// fluxCare tokens (see styles/app.css). Class strings are written out in full so
// Tailwind can find them when it scans this file. All text is weight 400.

const BUTTON_BASE =
  "inline-flex items-center justify-center gap-2 min-h-10 px-4 py-2 rounded-md border cursor-pointer disabled:opacity-55 disabled:cursor-not-allowed";
const BUTTON_VARIANTS = {
  primary: "bg-brand text-on-action border-transparent hover:bg-brand-strong",
  secondary: "bg-transparent text-heading border-control hover:bg-nav-hover",
  danger: "bg-status-danger text-on-danger border-transparent hover:brightness-95",
};
const BADGE_BASE =
  "inline-flex items-center px-2 rounded-full border border-default text-badge whitespace-nowrap";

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
    { class: `${BUTTON_BASE} ${BUTTON_VARIANTS[variant] ?? BUTTON_VARIANTS.primary}`, type: "button", onClick, disabled },
    [iconName ? icon(iconName) : null, label],
  );
}

const INPUT_BASE = "size-4 shrink-0 border border-control accent-brand cursor-pointer disabled:cursor-not-allowed";

/** Flowbite checkbox. `set(checked, indeterminate)` updates it without firing onChange. */
export function createCheckbox({ label, checked = false, indeterminate = false, disabled = false, onChange }) {
  const input = el("input", { type: "checkbox", class: `${INPUT_BASE} rounded-sm`, disabled });
  input.checked = checked;
  input.indeterminate = indeterminate;
  input.addEventListener("change", () => onChange?.(input.checked));
  const element = el("label", { class: "inline-flex items-center gap-2 cursor-pointer text-heading" }, [
    input,
    label ? el("span", { text: label }) : null,
  ]);
  const set = (nextChecked, nextIndeterminate = false) => {
    input.checked = nextChecked;
    input.indeterminate = nextIndeterminate;
  };
  return { element, input, set };
}

/** Flowbite radio button. */
export function createRadio({ name, value, label, checked = false, onChange }) {
  const input = el("input", { type: "radio", name, value, class: `${INPUT_BASE} rounded-full` });
  input.checked = checked;
  input.addEventListener("change", () => {
    if (input.checked) onChange?.(value);
  });
  return el("label", { class: "inline-flex items-center gap-2 cursor-pointer text-heading" }, [
    input,
    el("span", { text: label }),
  ]);
}

export function createBadge(text, tone = "neutral") {
  return el("span", { class: `${BADGE_BASE} ${tone === "info" ? "text-fg-brand" : "text-body-subtle"}`, text });
}

export function createCard({ title, children = [] }) {
  return el("section", { class: "flex flex-col gap-3 p-4 bg-tint border border-default rounded-md" }, [
    title ? el("h2", { class: "text-section", text: title }) : null,
    ...[].concat(children),
  ]);
}

export function pageHeader(title, description) {
  return el("header", { class: "flex flex-col gap-1" }, [
    el("h1", { class: "text-title", text: title }),
    description ? el("p", { class: "text-body-subtle", text: description }) : null,
  ]);
}

export function emptyState({ iconName, title, message }) {
  const symbol = iconName ? icon(iconName) : null;
  symbol?.classList.add("size-7", "text-fg-brand");
  return el("div", { class: "flex flex-col items-start gap-2 p-6 border border-dashed border-default rounded-md" }, [
    symbol,
    el("h2", { class: "text-section", text: title }),
    el("p", { text: message }),
  ]);
}

export function factList(entries) {
  const list = el("dl", { class: "grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 m-0" });
  for (const [term, value] of entries) {
    list.append(el("dt", { class: "text-body-subtle", text: term }), el("dd", { class: "m-0 text-heading", text: value }));
  }
  return list;
}

/**
 * A horizontal meter. The value is always also shown as text, so the bar is
 * never the only way to read it. `update(percent, text)` refreshes it.
 */
export function createMeter({ label, percent = null, text = "" }) {
  // Flowbite progress bar pattern.
  const fill = el("div", { class: "h-2 w-0 rounded-full bg-brand" });
  const track = el("div", { class: "w-full h-2 rounded-full bg-default overflow-hidden" }, fill);
  const value = el("span", { class: "text-heading" });
  const bar = el("div", { class: "flex flex-col gap-1", role: "meter", "aria-label": label, "aria-valuemin": "0", "aria-valuemax": "100" }, [
    el("div", { class: "flex justify-between gap-3 text-heading" }, [el("span", { text: label }), value]),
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
const TOAST_ICON_COLOURS = { error: "text-status-danger", success: "text-status-success", info: "text-fg-brand" };
const TOAST_LABELS = { error: "Error", success: "Done", info: "Notice" };

/** Shows a toast. Tone is conveyed by icon and label, not colour alone. */
export function toast(message, tone = "info", timeoutMs = 6000) {
  const host = document.getElementById("toasts");
  if (!host) return;
  const symbol = icon(TOAST_ICONS[tone] ?? "info");
  symbol.classList.add("mt-0.5", TOAST_ICON_COLOURS[tone] ?? "text-fg-brand");
  // Flowbite toast pattern. The shadow is the only one fluxCare allows.
  const node = el("div", {
    class: "flex items-start gap-3 max-w-[380px] px-4 py-3 rounded-md border border-default bg-page text-heading shadow-toast",
    role: tone === "error" ? "alert" : "status",
  }, [
    symbol,
    el("div", {}, [
      el("div", { class: "text-heading", text: TOAST_LABELS[tone] ?? "Notice" }),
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
    // Flowbite modal pattern on a native <dialog>, so focus trapping and Escape come from the browser.
    const dialog = el("dialog", {
      class: "dialog m-auto w-[calc(100%-32px)] max-w-[440px] p-6 rounded-lg border border-default bg-page text-body",
      "aria-labelledby": "dialog-title",
    });
    const finish = (result) => {
      dialog.close();
      dialog.remove();
      resolve(result);
    };
    dialog.append(
      el("h2", { id: "dialog-title", class: "text-section mb-2", text: title }),
      el("p", { text: message }),
      el("div", { class: "flex justify-end gap-2 mt-6" }, [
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
