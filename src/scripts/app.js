import { el, icon, createBadge, toast } from "./components.js";
import { reportFrontendError, normalizeError } from "./ipc.js";
import { ROUTES, findRoute, hashForRoute, routeIdFromHash } from "./routes.js";
import { applyTheme, loadPreference, watchSystemTheme } from "./theme.js";
import { renderView } from "./views/index.js";

const nav = document.getElementById("nav");
const view = document.getElementById("view");

function buildNav() {
  for (const route of ROUTES) {
    nav.append(
      el("a", { class: "nav-item", href: hashForRoute(route.id), "data-route": route.id }, [
        icon(route.icon),
        route.label,
        route.available ? null : createBadge("Soon"),
      ]),
    );
  }
}

function markActive(id) {
  for (const link of nav.querySelectorAll(".nav-item")) {
    if (link.dataset.route === id) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  }
}

let renderToken = 0;

async function navigate() {
  const route = findRoute(routeIdFromHash(window.location.hash));
  const token = ++renderToken;
  markActive(route.id);
  document.title = route.id === "overview" ? "fluxCare" : `${route.label} - fluxCare`;
  try {
    const page = await renderView(route);
    if (token !== renderToken) return; // a newer navigation won
    view.replaceChildren(page);
    view.scrollTop = 0;
  } catch (error) {
    handleError("view", error);
  }
}

function handleError(source, error) {
  const { message } = normalizeError(error);
  console.error(`[${source}]`, error);
  toast(message, "error");
  reportFrontendError(source, message);
}

window.addEventListener("error", (event) => handleError("window", event.error ?? event.message));
window.addEventListener("unhandledrejection", (event) => handleError("promise", event.reason));
window.addEventListener("hashchange", navigate);

applyTheme(loadPreference(window.localStorage));
watchSystemTheme(() => loadPreference(window.localStorage));
buildNav();
navigate();
