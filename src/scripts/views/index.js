import { renderClean } from "./clean.js";
import { renderOverview } from "./overview.js";
import { renderPlaceholder } from "./placeholder.js";
import { renderSettings } from "./settings.js";

/** Returns the page element (or a promise of it) for a route. */
export function renderView(route) {
  if (route.id === "overview") return renderOverview();
  if (route.id === "clean") return renderClean();
  if (route.id === "settings") return renderSettings();
  return renderPlaceholder(route);
}
