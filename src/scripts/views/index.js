import { renderClean } from "./clean.js";
import { renderMonitor } from "./monitor.js";
import { renderOverview } from "./overview.js";
import { renderPrivacy } from "./privacy.js";
import { renderProcesses } from "./processes.js";
import { renderUpdate } from "./update.js";
import { renderRegistry } from "./registry.js";
import { renderRepair } from "./repair.js";
import { renderPlaceholder } from "./placeholder.js";
import { renderUninstall } from "./uninstall.js";
import { renderStorage } from "./storage.js";
import { renderStartup } from "./startup.js";
import { renderServices } from "./services.js";
import { renderSettings } from "./settings.js";

/** Returns the page element (or a promise of it) for a route. */
export function renderView(route) {
  if (route.id === "overview") return renderOverview();
  if (route.id === "clean") return renderClean();
  if (route.id === "privacy") return renderPrivacy();
  if (route.id === "storage") return renderStorage();
  if (route.id === "monitor") return renderMonitor();
  if (route.id === "processes") return renderProcesses();
  if (route.id === "uninstall") return renderUninstall();
  if (route.id === "startup") return renderStartup();
  if (route.id === "services") return renderServices();
  if (route.id === "update") return renderUpdate();
  if (route.id === "registry") return renderRegistry();
  if (route.id === "repair") return renderRepair();
  if (route.id === "settings") return renderSettings();
  return renderPlaceholder(route);
}
