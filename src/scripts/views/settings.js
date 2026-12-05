import { createCard, el, factList, pageHeader } from "../components.js";
import { getAppInfo } from "../ipc.js";
import { applyTheme, loadPreference, PREFERENCES, savePreference } from "../theme.js";

const LABELS = {
  system: ["Match system", "Follows the Windows setting"],
  light: ["Light", "Always light"],
  dark: ["Dark", "Always dark"],
};

// The radio dot is drawn by fluxCare so it can turn white on the selected (filled) card.
const DOT =
  "inline-flex items-center justify-center shrink-0 size-4 rounded-full border border-control bg-page after:size-1.5 after:rounded-full after:bg-transparent " +
  "peer-checked:border-on-action peer-checked:bg-on-action peer-checked:after:bg-brand";

export async function renderSettings() {
  const current = loadPreference(window.localStorage);

  const cards = el("div", { class: "grid grid-cols-3 max-[720px]:grid-cols-1 gap-3" });
  const group = el("fieldset", { class: "flex flex-col border-0 m-0 p-0" }, [
    el("legend", { class: "p-0 mb-3 text-heading", text: "Theme" }),
    cards,
  ]);
  for (const pref of PREFERENCES) {
    const [title, hint] = LABELS[pref];
    // Flowbite radio-card pattern: the native radio stays in the tab order, the label is the card.
    const input = el("input", { type: "radio", name: "theme", value: pref, checked: pref === current, class: "peer sr-only" });
    input.addEventListener("change", () => {
      savePreference(window.localStorage, pref);
      applyTheme(pref);
    });
    cards.append(
      el("label", { class: "relative flex" }, [
        input,
        el("span", { class: `${DOT} mt-[3px] absolute left-4 top-3 pointer-events-none`, "aria-hidden": "true" }),
        el(
          "span",
          {
            class:
              "flex flex-col flex-1 min-h-14 pl-10 pr-4 py-2.5 rounded-md border border-control text-heading cursor-pointer hover:bg-nav-hover peer-checked:bg-brand peer-checked:border-brand peer-checked:text-on-action peer-checked:hover:bg-brand-strong peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-focus",
          },
          [el("span", { text: title }), el("span", { class: "text-caption opacity-90", text: hint })],
        ),
      ]),
    );
  }

  let version = "Not available";
  try {
    version = (await getAppInfo()).version;
  } catch {
    // Shown as "Not available".
  }

  return el("div", { class: "flex flex-col gap-6 max-w-[880px]" }, [
    pageHeader("Settings", "Preferences are stored on this PC only."),
    createCard({ title: "Appearance", children: group }),
    createCard({
      title: "Privacy",
      children: el("p", {
        class: "m-0",
        text: "fluxCare sends no telemetry, makes no network connections and uploads nothing. Logs stay on this PC.",
      }),
    }),
    createCard({
      title: "About",
      children: factList([
        ["Version", version],
        ["Licence", "MIT License"],
        ["Fonts", "Katagami, SIL Open Font License 1.1"],
        ["Icons", "Lucide, ISC License"],
      ]),
    }),
  ]);
}
