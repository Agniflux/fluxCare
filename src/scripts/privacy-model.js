// Pure logic for the Privacy page: browser rules grouped by kind of data.
// No DOM, so it can be tested with node.

/** Kinds of data, in the order the page shows them. */
export const TOPIC_ORDER = ["Temporary internet files", "Cookies", "Browsing history"];

const TOPIC_NOTES = {
  "Temporary internet files": "Pages and images saved to load sites faster.",
  Cookies: "Website data that keeps you signed in. Removing it signs you out of sites.",
  "Browsing history": "Visited sites, searches and downloads. Bookmarks and passwords are not touched.",
};

export function topicNote(topic) {
  return TOPIC_NOTES[topic] ?? "";
}

/** Browser rules for browsers found on this PC. */
export function browserRules(rules) {
  return rules.filter((r) => r.category === "Browsers" && r.installed);
}

/** One group per kind of data, each with its browsers A to Z. */
export function groupByTopic(rules) {
  const groups = new Map();
  for (const rule of rules) {
    const topic = rule.topic ?? "Other";
    if (!groups.has(topic)) groups.set(topic, []);
    groups.get(topic).push(rule);
  }
  const known = TOPIC_ORDER.filter((t) => groups.has(t));
  const extra = [...groups.keys()].filter((t) => !TOPIC_ORDER.includes(t)).sort();
  return [...known, ...extra].map((topic) => ({
    topic,
    rules: groups.get(topic).sort((a, b) => (a.app ?? "").localeCompare(b.app ?? "", "en")),
  }));
}

/** Names of selected browsers that are open now (their files may be locked). */
export function openBrowsers(rules, selected) {
  const names = rules.filter((r) => selected.has(r.id) && r.running).map((r) => r.app);
  return [...new Set(names)].sort();
}

export function closeFirstText(names) {
  if (names.length === 0) return "";
  const list = names.length === 1 ? names[0] : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
  return `${list} ${names.length === 1 ? "is" : "are"} open. Close ${names.length === 1 ? "it" : "them"} first, or files in use will be skipped. fluxCare never closes programs for you.`;
}

export function privacyConfirmMessage(totals, mode, names) {
  const what = `${totals.count.toLocaleString("en-US")} ${totals.count === 1 ? "item" : "items"}`;
  const how = mode === "permanent"
    ? "They are deleted permanently and cannot be restored."
    : "They go to the Recycle Bin, where a copy of your browsing data stays until you empty it.";
  const open = closeFirstText(names);
  return `Remove ${what} of browser data? ${how}${open ? ` ${open}` : ""}`;
}

/** Short heading for the "browser is open" notice. Empty when none are open. */
export function closeFirstTitle(names) {
  if (names.length === 0) return "";
  const list = names.length === 1 ? names[0] : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
  return `Close ${list} to clean ${names.length === 1 ? "its" : "their"} data.`;
}

const TOPIC_CAUTIONS = {
  Cookies: "Unticked by default. Removing cookies signs you out of most sites.",
  "Browsing history": "Unticked by default.",
};

/** Extra line for kinds of data that start unticked. */
export function topicCaution(topic) {
  return TOPIC_CAUTIONS[topic] ?? "";
}
