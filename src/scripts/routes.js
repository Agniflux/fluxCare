// Single source of truth for navigation. Pure data, no DOM.
// `release` and `phase` come from the fluxCare roadmap and drive the
// "not available yet" page for modules that are not built.

export const DEFAULT_ROUTE = "overview";

export const ROUTES = [
  { id: "overview", label: "Overview", icon: "layout-dashboard", available: true },
  { id: "clean", label: "Clean", icon: "brush-cleaning", available: true,
    summary: "Find temporary files and caches, preview exactly what would be removed, and clean only what you approve." },
  { id: "privacy", label: "Privacy", icon: "eye-off", available: true,
    summary: "Review browser cache, cookies and history separately, with a detailed preview for every action." },
  { id: "registry", label: "Registry", icon: "database", available: true,
    summary: "Find registry entries that point at missing files, back them up, and remove only what you approve." },
  { id: "startup", label: "Startup", icon: "rocket", available: true,
    summary: "See what starts with Windows, turn entries off or on, and restore the original settings." },
  { id: "uninstall", label: "Uninstall", icon: "package-x", available: true,
    summary: "List installed apps, run their own uninstallers, and review possible leftovers before removing anything." },
  { id: "storage", label: "Storage", icon: "hard-drive", available: true,
    summary: "See where disk space goes: folder sizes, large files and duplicate files." },
  { id: "monitor", label: "Monitor", icon: "activity", available: true,
    summary: "Watch CPU, memory, disk and network use as it happens." },
  { id: "processes", label: "Processes", icon: "cpu", available: true,
    summary: "See what is running, how much memory and CPU each program uses, and end a program you choose." },
  { id: "services", label: "Services", icon: "cog", available: true,
    summary: "See Windows services, and start, stop or change them with your confirmation." },
  { id: "repair", label: "Repair", icon: "wrench", available: true,
    summary: "Run Windows maintenance tools such as SFC and DISM, only after you approve them." },
  { id: "update", label: "Update", icon: "refresh-cw", available: true,
    summary: "See which apps have a newer version and update the ones you choose." },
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

