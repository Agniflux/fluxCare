import { createCard, createBadge, emptyState, el, pageHeader } from "../components.js";

/** Page for a module that is on the roadmap but not built yet. Shows no data. */
export function renderPlaceholder(route) {
  return el("div", { class: "view-inner" }, [
    pageHeader(route.label, route.summary),
    createCard({
      children: [
        createBadge(`Planned for fluxCare ${route.release}`, "info"),
        emptyState({
          iconName: route.icon,
          title: "Not available yet",
          message: `${route.label} is planned for Phase ${route.phase} of the roadmap. This page does not scan, read or change anything on your PC.`,
        }),
      ],
    }),
  ]);
}
