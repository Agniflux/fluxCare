// What the registry check will look at (Phase 8.5). Pure data and helpers, no
// DOM. The list and wording are fluxCare's own. Every check is off by default,
// as docs/feature-matrix.md requires. Nothing here reads the registry: the
// backend for these checks does not exist yet.

export const REGISTRY_AREAS = ["Programs", "Files and types", "System"];

export const REGISTRY_CHECKS = [
  { id: "reg.app-paths", area: "Programs", risk: "low", name: "Program shortcuts to missing files",
    description: "Entries that let Windows start a program by name, where the program file is gone." },
  { id: "reg.uninstall-entries", area: "Programs", risk: "medium", name: "Uninstall entries for removed programs",
    description: "Apps listed in Settings > Apps whose uninstaller no longer exists." },
  { id: "reg.installer-records", area: "Programs", risk: "medium", name: "Leftover installer records",
    description: "Records of installer packages whose files are no longer on this PC." },
  { id: "reg.startup-missing", area: "Programs", risk: "low", name: "Startup entries for missing programs",
    description: "Entries that try to start a program at sign-in that no longer exists. Working entries are managed in Startup." },
  { id: "reg.browser-helpers", area: "Programs", risk: "medium", name: "Browser add-on records for missing files",
    description: "Old browser add-on registrations that point to files that are gone." },
  { id: "reg.mui-cache", area: "Programs", risk: "low", name: "Program name cache for removed programs",
    description: "Display names Windows remembered for programs that have since been removed." },
  { id: "reg.file-types", area: "Files and types", risk: "medium", name: "File types with no program",
    description: "File extensions linked to a program that is no longer installed." },
  { id: "reg.open-with", area: "Files and types", risk: "low", name: "Stale \"Open with\" choices",
    description: "Programs offered in the \"Open with\" menu that no longer exist." },
  { id: "reg.shared-dlls", area: "Files and types", risk: "high", name: "Shared library counts for missing files",
    description: "Usage counts for shared libraries that are gone. Wrong changes here can break other programs." },
  { id: "reg.fonts", area: "Files and types", risk: "low", name: "Fonts registered but missing",
    description: "Font entries whose font file is no longer in the Fonts folder." },
  { id: "reg.help-files", area: "Files and types", risk: "low", name: "Help file references to missing files",
    description: "Links to help files that were removed with their program." },
  { id: "reg.sound-events", area: "Files and types", risk: "low", name: "Sound events with missing sound files",
    description: "Windows sounds set to a file that no longer exists." },
  { id: "reg.firewall-rules", area: "System", risk: "medium", name: "Firewall rules for removed programs",
    description: "Windows Firewall rules that allow or block a program that is no longer installed." },
  { id: "reg.services", area: "System", risk: "high", name: "Services pointing to missing programs",
    description: "Windows services whose program file is gone. Services Windows needs are always left alone." },
];

/** Checks grouped by area, in the fixed area order. */
export function groupChecks(checks = REGISTRY_CHECKS) {
  return REGISTRY_AREAS.map((area) => ({ area, checks: checks.filter((c) => c.area === area) })).filter((g) => g.checks.length > 0);
}

/** Registry checks start with nothing ticked. */
export function defaultRegistrySelection() {
  return new Set();
}

/** The word a person types to confirm a registry change (typed confirmation, feature matrix section 4). */
export const REGISTRY_CONFIRM_WORD = "REGISTRY";

export function typedConfirmMatches(text) {
  return typeof text === "string" && text.trim() === REGISTRY_CONFIRM_WORD;
}
