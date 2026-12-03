import { createCard, el, pageHeader } from "../components.js";
import { applyTheme, loadPreference, PREFERENCES, savePreference } from "../theme.js";

const LABELS = { system: "Match system", light: "Light", dark: "Dark" };

export function renderSettings() {
  const current = loadPreference(window.localStorage);

  const group = el("fieldset", { class: "option-group" }, [el("legend", { text: "Theme" })]);
  for (const pref of PREFERENCES) {
    const input = el("input", { type: "radio", name: "theme", value: pref, checked: pref === current });
    input.addEventListener("change", () => {
      savePreference(window.localStorage, pref);
      applyTheme(pref);
    });
    group.append(el("label", { class: "option" }, [input, el("span", { text: LABELS[pref] })]));
  }

  return el("div", { class: "view-inner" }, [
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
