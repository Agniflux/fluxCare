import { renderClean } from "./clean.js";
import { renderOverview } from "./overview.js";
import { renderProcesses } from "./processes.js";
import { renderPlaceholder } from "./placeholder.js";
import { renderServices } from "./services.js";
import { renderSettings } from "./settings.js";

/** Returns the page element (or a promise of it) for a route. */
export function renderView(route) {
  if (route.id === "overview") return renderOverview();
  if (route.id === "clean") return renderClean();
  if (route.id === "processes") return renderProcesses();
  if (route.id === "services") return renderServices();
  if (route.id === "settings") return renderSettings();
  return renderPlaceholder(route);
}
