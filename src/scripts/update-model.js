// Pure helpers for the Update page. No DOM and no IPC.

/** Sort and filter the list of apps that have a newer version. */
export function filterUpdates(items, query) {
  const q = (query ?? "").trim().toLowerCase();
  const list = q ? items.filter((u) => `${u.name} ${u.id}`.toLowerCase().includes(q)) : items;
  return [...list].sort((a, b) => a.name.localeCompare(b.name, "en", { sensitivity: "base" }));
}

export function updateCountText(n) {
  if (n === 0) return "Everything winget knows about is up to date.";
  return `${n.toLocaleString("en-US")} ${n === 1 ? "app has" : "apps have"} a newer version.`;
}

/** Plain-language outcome of one update. */
export function updateOutcome(result, name) {
  switch (result.verdict) {
    case "ok":
      return { tone: "success", message: `${name} was updated.` };
    case "cancelled":
      return { tone: "info", message: `The update of ${name} was stopped.` };
    default:
      return { tone: "error", message: `${name} could not be updated. It may need to be closed first, or need administrator rights.` };
  }
}

/** Apps installed from the Microsoft Store are updated by the Store; say so instead of hiding them. */
export function sourceLabel(source) {
  if (source === "msstore") return "Microsoft Store";
  if (source === "winget") return "winget";
  return source || "unknown";
}

/** Installed drivers filtered by name, class, maker or version, grouped by device class. */
export function groupDrivers(drivers, query) {
  const q = (query ?? "").trim().toLowerCase();
  const list = q ? drivers.filter((d) => `${d.name} ${d.class} ${d.provider ?? ""} ${d.version}`.toLowerCase().includes(q)) : drivers;
  const groups = new Map();
  for (const d of list) {
    if (!groups.has(d.class)) groups.set(d.class, []);
    groups.get(d.class).push(d);
  }
  return [...groups.entries()]
    .sort((a, b) => a[0].localeCompare(b[0], "en", { sensitivity: "base" }))
    .map(([className, items]) => ({ className, items }));
}

export function driverCountText(n) {
  return `${n.toLocaleString("en-US")} ${n === 1 ? "driver" : "drivers"} installed.`;
}
