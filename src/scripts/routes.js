// Single source of truth for navigation. Pure data, no DOM.
// `release` and `phase` come from the fluxCare roadmap and drive the
// "not available yet" page for modules that are not built.

export const DEFAULT_ROUTE = "overview";

export const ROUTES = [
  { id: "overview", label: "Overview", icon: "layout-dashboard", available: true },
  { id: "clean", label: "CareClean", icon: "sparkles", available: false, phase: 3, release: "0.1.0",
    summary: "Find temporary files and caches, preview exactly what would be removed, and clean only what you approve." },
  { id: "privacy", label: "CarePrivacy", icon: "shield-check", available: false, phase: 4, release: "0.2.0",
    summary: "Review browser cache, cookies and history separately, with a detailed preview for every action." },
  { id: "startup", label: "CareStartup", icon: "rocket", available: false, phase: 5, release: "0.2.0",
    summary: "See what starts with Windows, turn entries off or on, and restore the original settings." },
  { id: "uninstall", label: "CareUninstall", icon: "package-x", available: false, phase: 6, release: "0.3.0",
    summary: "List installed apps, run their own uninstallers, and review possible leftovers before removing anything." },
  { id: "storage", label: "CareStorage", icon: "hard-drive", available: false, phase: 7, release: "0.3.0",
    summary: "See where disk space goes: large files and folder sizes." },
  { id: "monitor", label: "CareMonitor", icon: "activity", available: false, phase: 7, release: "0.3.0",
    summary: "Watch CPU, memory and disk use." },
  { id: "repair", label: "CareRepair", icon: "wrench", available: false, phase: 8, release: "1.0.0",
    summary: "Run Windows maintenance tools such as SFC and DISM, only after you approve them." },
  { id: "settings", label: "Settings", icon: "settings", available: true },
];

export function findRoute(id) {
  return ROUTES.find((route) => route.id === id) ?? null;
}

/**
 * Turns a location hash such as "#/clean" into a known route id.
 * Anything unknown, empty or malformed falls back to the default route.
 */
export function routeIdFromHash(hash) {
  if (typeof hash !== "string") return DEFAULT_ROUTE;
  const match = /^#\/([a-z]+)\/?$/.exec(hash);
  if (!match) return DEFAULT_ROUTE;
  return findRoute(match[1]) ? match[1] : DEFAULT_ROUTE;
}

export function hashForRoute(id) {
  return `#/${findRoute(id) ? id : DEFAULT_ROUTE}`;
}
