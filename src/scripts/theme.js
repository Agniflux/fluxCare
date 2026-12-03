// Theme handling. The pure functions are unit tested; applyTheme touches the DOM.

export const THEME_KEY = "fluxcare.theme";
export const PREFERENCES = ["system", "light", "dark"];

export function normalizePreference(value) {
  return PREFERENCES.includes(value) ? value : "system";
}

/** Resolves a preference to the concrete theme to render. */
export function resolveTheme(preference, systemPrefersDark) {
  const pref = normalizePreference(preference);
  if (pref === "system") return systemPrefersDark ? "dark" : "light";
  return pref;
}

export function loadPreference(storage) {
  try {
    return normalizePreference(storage?.getItem(THEME_KEY));
  } catch {
    return "system";
  }
}

export function savePreference(storage, preference) {
  try {
    storage?.setItem(THEME_KEY, normalizePreference(preference));
    return true;
  } catch {
    return false;
  }
}

export function applyTheme(preference, doc = document, win = window) {
  const prefersDark = win.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
  doc.documentElement.dataset.theme = resolveTheme(preference, prefersDark);
}

/** Re-applies the theme when the OS theme changes and the user chose "system". */
export function watchSystemTheme(getPreference, win = window) {
  const query = win.matchMedia?.("(prefers-color-scheme: dark)");
  if (!query) return;
  query.addEventListener("change", () => {
    if (getPreference() === "system") applyTheme("system");
  });
}
