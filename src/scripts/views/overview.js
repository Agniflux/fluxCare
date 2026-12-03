import { createCard, el, emptyState, factList, pageHeader } from "../components.js";
import { getAppInfo } from "../ipc.js";

const PROMISES = [
  "Free and open source.",
  "No advertisements and no bundled software.",
  "No telemetry or analytics.",
  "Nothing is deleted without a preview and your confirmation.",
];

export async function renderOverview() {
  const root = el("div", { class: "view-inner" }, [
    pageHeader("Overview", "System health will appear here once system monitoring is built."),
  ]);

  const about = createCard({ title: "This app" });
  try {
    const info = await getAppInfo();
    about.append(
      factList([
        ["Name", info.name],
        ["Version", info.version],
        ["Platform", `${info.os} (${info.arch})`],
        ["Build", info.debug_build ? "Debug" : "Release"],
      ]),
    );
  } catch (error) {
    about.append(el("p", { text: error.message }));
  }

  const health = createCard({
    title: "System health",
    children: emptyState({
      iconName: "activity",
      title: "No measurements yet",
      message: "CPU, memory and disk information arrive in Phase 2. fluxCare never shows placeholder numbers as real readings.",
    }),
  });

  const promises = createCard({
    title: "Our commitments",
    children: el("ul", { class: "promise-list" }, PROMISES.map((text) => el("li", { text }))),
  });

  root.append(el("div", { class: "overview-grid" }, [about, promises]), health);
  return root;
}
