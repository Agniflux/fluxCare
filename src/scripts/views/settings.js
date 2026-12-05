import { createCard, el, pageHeader } from "../components.js";
import { applyTheme, loadPreference, PREFERENCES, savePreference } from "../theme.js";

const LABELS = { system: "Match system", light: "Light", dark: "Dark" };

export function renderSettings() {
  const current = loadPreference(window.localStorage);

  const group = el("fieldset", { class: "flex flex-wrap gap-2 border-0 m-0 p-0" }, [
    el("legend", { class: "p-0 mb-2 text-heading", text: "Theme" }),
  ]);
  for (const pref of PREFERENCES) {
    // Flowbite radio-card pattern: the native radio stays in the tab order, the label is the card.
    const input = el("input", { type: "radio", name: "theme", value: pref, checked: pref === current, class: "peer sr-only" });
    input.addEventListener("change", () => {
      savePreference(window.localStorage, pref);
      applyTheme(pref);
    });
    group.append(
      el("label", { class: "relative" }, [
        input,
        el("span", {
          class:
            "inline-flex items-center min-h-10 px-4 py-2 rounded-md border border-control text-heading cursor-pointer hover:bg-nav-hover peer-checked:bg-brand peer-checked:border-brand peer-checked:text-on-action peer-checked:hover:bg-brand-strong peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-focus",
          text: LABELS[pref],
        }),
      ]),
    );
  }

  return el("div", { class: "flex flex-col gap-6 max-w-[880px]" }, [
    pageHeader("Settings", "Preferences are stored on this PC only."),
    createCard({ title: "Appearance", children: group }),
    createCard({
      title: "Privacy",
      children: el("p", {
        text: "fluxCare sends no telemetry, makes no network connections and uploads nothing. Logs stay on this PC.",
      }),
    }),
  ]);
}
