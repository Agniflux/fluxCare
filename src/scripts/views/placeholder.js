import { createCard, createBadge, emptyState, el, pageHeader } from "../components.js";

function withClass(node, className) {
  node.classList.add(className);
  return node;
}

/** Page for a module that is on the roadmap but not built yet. Shows no data. */
export function renderPlaceholder(route) {
  return el("div", { class: "flex flex-col gap-6 max-w-[880px]" }, [
    pageHeader(route.label, route.summary),
    createCard({
      children: [
        withClass(createBadge(`Planned for fluxCare ${route.release}`, "info"), "self-start"),
        emptyState({
          iconName: route.icon,
          title: "Not available yet",
          message: `${route.label} is planned for Phase ${route.phase} of the roadmap. This page does not scan, read or change anything on your PC.`,
        }),
      ],
    }),
  ]);
}
