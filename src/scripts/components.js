// Small DOM builders for reusable UI. No innerHTML anywhere: text is always
// set with textContent so nothing from the backend or a file name can inject markup.
//
// Styling: Tailwind utility classes following Flowbite component patterns, with
// fluxCare tokens (see styles/app.css). Class strings are written out in full so
// Tailwind can find them when it scans this file. All text is weight 400.

// Buttons, search boxes and selects share one height (40 px) and text size (15 px)
// so they line up in toolbars and action rows.
const BUTTON_BASE =
  "inline-flex items-center justify-center gap-2 h-10 px-4 rounded-md border text-cell whitespace-nowrap cursor-pointer disabled:opacity-55 disabled:cursor-not-allowed";
const FIELD_BASE =
  "h-10 w-full rounded-sm border border-control bg-page text-heading text-cell disabled:opacity-55 disabled:cursor-not-allowed";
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

// Drawn by the "choice" class in styles/app.css (brand fill, check, dash and dot).
const INPUT_BASE = "choice";

/** Flowbite checkbox. `set(checked, indeterminate)` updates it without firing onChange. */
export function createCheckbox({ label, checked = false, indeterminate = false, disabled = false, onChange }) {
  const input = el("input", { type: "checkbox", class: INPUT_BASE, disabled });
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
  const input = el("input", { type: "radio", name, value, class: INPUT_BASE });
  input.checked = checked;
  input.addEventListener("change", () => {
    if (input.checked) onChange?.(value);
  });
  return el("label", { class: "inline-flex items-center gap-2 cursor-pointer text-heading" }, [
    input,
    el("span", { text: label }),
  ]);
}

/**
 * Search box with a leading search icon. `width` holds Tailwind width classes for
 * the wrapper. Returns { element, input }.
 */
export function createSearch({ label, placeholder = "", width = "w-80 max-w-full" }) {
  const input = el("input", {
    type: "search",
    placeholder,
    "aria-label": label,
    class: `${FIELD_BASE} ps-10 pe-10 [&::-webkit-search-cancel-button]:hidden`,
  });
  const symbol = icon("search");
  symbol.classList.add("absolute", "start-3", "top-1/2", "-translate-y-1/2", "text-body-subtle", "pointer-events-none");
  // fluxCare's own clear button replaces the browser's, so it follows the theme.
  const clear = el(
    "button",
    {
      type: "button",
      class: "hidden absolute end-2 top-1/2 -translate-y-1/2 items-center justify-center size-7 rounded-sm text-heading cursor-pointer hover:bg-nav-hover",
      "aria-label": "Clear search",
      onClick: () => {
        input.value = "";
        input.dispatchEvent(new Event("input", { bubbles: true }));
        input.focus();
      },
    },
    icon("x"),
  );
  const sync = () => {
    clear.classList.toggle("hidden", input.value === "");
    clear.classList.toggle("inline-flex", input.value !== "");
  };
  input.addEventListener("input", sync);
  return { element: el("div", { class: `relative min-w-0 ${width}` }, [symbol, input, clear]), input };
}

/**
 * Select with a chevron drawn by fluxCare (it follows the theme colour), not the
 * browser's or Flowbite's arrow. Options are { value, text }. Returns { element, select }.
 */
export function createSelect({ label, id, options, value, disabled = false, width = "w-48" }) {
  const select = el(
    "select",
    { id, "aria-label": id ? null : label, disabled, class: `${FIELD_BASE} appearance-none bg-none ps-3 pe-9 cursor-pointer` },
    options.map((o) => el("option", { value: o.value, text: o.text, selected: o.value === value })),
  );
  const chevron = icon("chevron-down");
  chevron.classList.add("absolute", "end-3", "top-1/2", "-translate-y-1/2", "size-4", "text-heading", "pointer-events-none");
  return { element: el("div", { class: `relative shrink-0 ${width}` }, [select, chevron]), select };
}

const BADGE_TONES = {
  neutral: "border-default text-body-subtle",
  info: "border-default text-fg-brand",
  // Status colours are fills with an icon and a label, never colour alone.
  warning: "border-status-warning bg-status-warning text-on-warning",
};

/** Pill badge. `iconName` adds a 14 px icon before the text. */
export function createBadge(text, tone = "neutral", iconName = null) {
  const symbol = iconName ? icon(iconName) : null;
  symbol?.classList.add("size-3.5");
  return el("span", { class: `${BADGE_BASE} gap-1 ${BADGE_TONES[tone] ?? BADGE_TONES.neutral}` }, [symbol, text]);
}

/** "Medium risk" or "High risk" pill, in the warning fill with a warning icon. */
export function riskBadge(label) {
  return createBadge(label, "warning", "triangle-alert");
}

/** Tinted notice with an info icon: a heading-colour line and an optional caption. */
export function createNotice({ title, message, role = "note" }) {
  const symbol = icon("info");
  symbol.classList.add("mt-0.5", "text-fg-brand");
  return el("div", { class: "flex items-start gap-3 px-4 py-3 bg-tint border border-default rounded-md", role }, [
    symbol,
    el("div", { class: "flex flex-col" }, [
      el("p", { class: "m-0 text-heading", text: title }),
      message ? el("p", { class: "m-0 text-caption text-body-subtle", text: message }) : null,
    ]),
  ]);
}

/** Caption with a leading 16 px info icon. */
export function infoCaption(text) {
  const symbol = icon("info");
  symbol.classList.add("size-4", "shrink-0");
  return el("p", { class: "m-0 flex items-start gap-2 text-caption text-body-subtle" }, [symbol, text]);
}

/** Numbered steps, each number in a small outlined circle. */
export function stepList(steps) {
  return el(
    "ol",
    { class: "m-0 p-0 list-none flex flex-col gap-3" },
    steps.map((text, i) =>
      el("li", { class: "flex gap-3" }, [
        el("span", {
          class: "inline-flex items-center justify-center shrink-0 size-6 rounded-full border border-default text-badge text-heading",
          "aria-hidden": "true",
          text: String(i + 1),
        }),
        el("span", { text }),
      ]),
    ),
  );
}

/**
 * Sortable table header cell. Inactive columns show a two-way chevron in the
 * caption colour; the sorted column is in the heading colour with its direction.
 */
export function sortHeader({ label, align = "left", active, dir, onClick, extraClass = "" }) {
  const arrow = icon(active ? (dir === "asc" ? "chevron-up" : "chevron-down") : "chevrons-up-down");
  arrow.classList.add("size-4");
  const right = align === "right";
  return el(
    "th",
    {
      scope: "col",
      class: `px-3 py-1.5 font-normal ${right ? "text-right" : "text-left"} ${extraClass}`,
      "aria-sort": active ? (dir === "asc" ? "ascending" : "descending") : "none",
    },
    el(
      "button",
      {
        type: "button",
        class: `inline-flex items-center gap-1 cursor-pointer hover:text-heading ${active ? "text-heading" : "text-body-subtle"} ${right ? "flex-row-reverse" : ""}`,
        onClick,
      },
      [label, arrow],
    ),
  );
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
  const list = el("dl", { class: "grid grid-cols-[max-content_minmax(0,1fr)] gap-x-6 gap-y-1 m-0" });
  for (const [term, value] of entries) {
    list.append(el("dt", { class: "text-body-subtle", text: term }), el("dd", { class: "m-0 text-heading", text: value }));
  }
  return list;
}

/**
 * A horizontal meter. The value is always also shown as text, so the bar is
 * never the only way to read it. `update(percent, text, label?)` refreshes it.
 */
export function createMeter({ label, percent = null, text = "" }) {
  // Flowbite progress bar pattern.
  const fill = el("div", { class: "h-2 w-0 rounded-full bg-brand" });
  const track = el("div", { class: "w-full h-2 rounded-full bg-default overflow-hidden" }, fill);
  const value = el("span", { class: "text-heading shrink-0" });
  const name = el("span", { class: "min-w-0", text: label });
  const bar = el("div", { class: "flex flex-col gap-1", role: "meter", "aria-label": label, "aria-valuemin": "0", "aria-valuemax": "100" }, [
    el("div", { class: "flex justify-between gap-3 text-heading" }, [name, value]),
    track,
  ]);
  // `nextLabel` (optional) replaces the label on the left, for progress that names its current step.
  const update = (nextPercent, nextText, nextLabel) => {
    if (nextLabel != null) name.textContent = nextLabel;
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

const TOAST_ICONS = { error: "x", success: "check", info: "info" };
// Success and error icons sit in a filled status circle; info uses the accent colour.
const TOAST_DISCS = { error: "bg-status-danger text-on-danger", success: "bg-status-success text-on-warning" };
const TOAST_LABELS = { error: "Error", success: "Done", info: "Notice" };

/** Shows a toast. Tone is conveyed by icon and label, not colour alone. */
export function toast(message, tone = "info", timeoutMs = 6000) {
  const host = document.getElementById("toasts");
  if (!host) return;
  const glyph = icon(TOAST_ICONS[tone] ?? "info");
  let symbol = glyph;
  if (TOAST_DISCS[tone]) {
    glyph.classList.add("size-4");
    symbol = el("span", { class: `inline-flex items-center justify-center shrink-0 size-6 rounded-full ${TOAST_DISCS[tone]}`, "aria-hidden": "true" }, glyph);
  } else {
    glyph.classList.add("mt-0.5", "text-fg-brand");
  }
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
export function confirmDialog({ title, message, confirmLabel = "Confirm", cancelLabel = "Cancel", destructive = false, confirmIcon }) {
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
        createButton({ label: confirmLabel, variant: destructive ? "danger" : "primary", iconName: confirmIcon, onClick: () => finish(true) }),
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

/**
 * Confirmation step with extra content (radios, checkboxes). `content` is a DOM
 * node the caller reads after this resolves true. `isValid()` is checked on confirm.
 */
export function formDialog({ title, message, content, confirmLabel = "Apply", isValid = () => true }) {
  return new Promise((resolve) => {
    const dialog = el("dialog", {
      class: "dialog m-auto w-[calc(100%-32px)] max-w-[440px] p-6 rounded-lg border border-default bg-page text-body",
      "aria-labelledby": "dialog-title",
    });
    const finish = (result) => {
      dialog.close();
      dialog.remove();
      resolve(result);
    };
    // A missing message must not become the text "null": append() stringifies null.
    dialog.append(
      ...[
        el("h2", { id: "dialog-title", class: "text-section mb-2", text: title }),
        message ? el("p", { class: "mb-3", text: message }) : null,
        content,
        el("div", { class: "flex justify-end gap-2 mt-6" }, [
          createButton({ label: "Cancel", variant: "secondary", onClick: () => finish(false) }),
          createButton({ label: confirmLabel, onClick: () => { if (isValid()) finish(true); } }),
        ]),
      ].filter(Boolean),
    );
    dialog.addEventListener("cancel", (event) => {
      event.preventDefault();
      finish(false);
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}

const SVG_NS = "http://www.w3.org/2000/svg";

/**
 * Small line chart. `update(runsByLine)` takes, for each line, the point
 * strings from linePoints(). Colour is never the only cue: each chart has a
 * text value and a label next to it.
 */
export function createSparkline({ label, width = 300, height = 64, lines = 1, tones = ["text-fg-brand", "text-body-subtle"] }) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
  svg.setAttribute("preserveAspectRatio", "none");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-label", label);
  svg.setAttribute("class", "w-full h-16 border-b border-default");
  // A dashed guide at the middle of the chart.
  const guide = document.createElementNS(SVG_NS, "line");
  guide.setAttribute("x1", "0");
  guide.setAttribute("x2", String(width));
  guide.setAttribute("y1", String(height / 2));
  guide.setAttribute("y2", String(height / 2));
  guide.setAttribute("stroke", "currentColor");
  guide.setAttribute("class", "text-brand-sky");
  guide.setAttribute("stroke-dasharray", "4 4");
  guide.setAttribute("vector-effect", "non-scaling-stroke");
  svg.append(guide);
  const groups = Array.from({ length: lines }, (_, i) => {
    const g = document.createElementNS(SVG_NS, "g");
    g.setAttribute("class", tones[i % tones.length]);
    g.setAttribute("fill", "none");
    g.setAttribute("stroke", "currentColor");
    g.setAttribute("stroke-width", "1.5");
    g.setAttribute("stroke-linejoin", "round");
    g.setAttribute("vector-effect", "non-scaling-stroke");
    svg.append(g);
    return g;
  });
  const update = (runsByLine) => {
    groups.forEach((g, i) => {
      g.replaceChildren(
        ...(runsByLine[i] ?? []).map((points) => {
          const line = document.createElementNS(SVG_NS, "polyline");
          line.setAttribute("points", points);
          line.setAttribute("vector-effect", "non-scaling-stroke");
          return line;
        }),
      );
    });
  };
  return { element: svg, update };
}
