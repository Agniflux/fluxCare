# fluxCare feature matrix

Where each planned feature comes from, where it lives in fluxCare, and how risky it is.

**Source:** `Plan` = master build plan. `Shot` = seen in a CCleaner 7 screenshot (20 screens reviewed). `Folder` = the earlier prototype in `New folder` (features only). **Status:** `planned`, `needs verification` (not yet seen in a screenshot), `needs decision`, `declined`.

**Rules for using the references.** fluxCare implements features, not CCleaner's look or assets. It uses its own rule format and rule content, its own wording, the fluxCare design system and its own layout. Nothing from the decompiled prototype data (rule file, strings, palette, operation tables) is copied. Ads, Pro lock badges, upgrade buttons, issue-count badges and usage-data sharing are not carried over.

**Owner decision (recorded):** the registry cleaner, free-space wipe, SSD TRIM, saved-credential and network-password deletion, and event-log clearing are allowed. They keep the safeguards in the last section.

## 1. Features seen in screenshots

| # | Feature | Source | Module | Phase | Status | Notes and safeguards |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Combined health scan ("nothing is cleaned without asking") | Shot | Overview | 2, 3 | planned | Summary of clutter found; no auto-apply. |
| 2 | Junk categories tree: Windows, Applications, System, Multimedia, Utilities, Windows Store, AI Tools, Advanced, Internet | Shot | CareClean | 2.5, 3 | planned | Tri-state tree; categories come from rules files; "AI Tools" and "Advanced" off by default. |
| 3 | Select all, "N selected", refresh, configure, scan, clean | Shot | CareClean | 3 | planned | Configure = rule options (which folders, age limits). |
| 4 | Explainer pane before first scan | Shot | CareClean | 3 | planned | Own copy. |
| 5 | Detect installed browsers; per-browser expandable items | Shot | CarePrivacy | 4 | planned | Edge, Chrome, Thunderbird seen; add Firefox, Brave, Opera, Vivaldi. Warn if the browser is open. Preserve essential databases. |
| 6 | Registry issue classes: Application Paths, Browser Helper, Firewall Rules, Fonts, Help Files, Installers, Interface, Invalid File Extensions, Missing Shared DLLs, MUI Cache, more not yet seen | Shot | CareRegistry | 8.5 | planned | Owner-approved. Preview each key, `.reg` backup first, keep and list last 5+ backups, restore button, never automatic, no speed claims. Default off. |
| 7 | Installed apps list: search, sort by name, install date, usage, size; multi-select; row menu | Shot | CareUninstall | 6 | planned | Launch the app's registered uninstaller. Usage shown only if real data exists, else "Unknown". |
| 8 | Uninstall permanently | Shot | CareUninstall | 6 | planned | Native uninstaller, then leftover review with approval. |
| 9 | Uninstall temporarily | Shot | CareUninstall | later | needs decision | Needs archive and restore of an app. Risky. Not planned until you decide. |
| 10 | Duplicate finder: all drives or chosen folders; duplicate and hidden files | Shot | CareStorage | 7 | planned | Size, then partial hash, then full hash. Read-only scan; review; keep-one rule; Recycle Bin only; protected paths. |
| 11 | Cloud drive cleaner | Shot (menu only) | CareStorage | later | needs verification | No screen seen yet. |
| 12 | Active, sleeping and excluded apps with impact High, Medium, Low; sleep, activate, activate all | Shot | CareMonitor | later | needs decision | Appears to block or suspend background apps. Master plan forbids ending apps automatically. Proposal: read-only background-apps list with impact first; suspend only if you approve a design. |
| 13 | Startup apps: name, publisher, path, on/off | Shot | CareStartup | 5 | planned | Back up original state before each change; restore. |
| 14 | Scheduled tasks list with enable/disable | Shot | CareStartup | 5 | planned | Warn on system-critical tasks. Needs admin for some. |
| 15 | Context menu entries by type (Directory, Desktop background, File) with enable/disable | Shot | CareStartup | 5 | planned | Reversible toggles with backup. |
| 16 | Windows services list: name, publisher, startup type toggle | Shot | CareStartup | 5 | planned | Admin required; warn and block known critical services. |
| 17 | Software updater: outdated, up to date, skipped; current vs new version; importance | Shot | CareUpdate | after 1.0 | planned | Needs network. Opt-in, user-started, via `winget`. Off by default. |
| 18 | Driver updater: outdated, up to date, skipped; categories; restore previous version; filter | Shot | CareDrivers | after 1.0 | needs decision | Start read-only (list, dates). Updates via Windows Update only, with a restore point. |
| 19 | Settings tabs: General, Menu, Scheduling, Updates, Privacy, About, Help | Shot | Settings | each phase | planned | Scheduling off by default, opt-in, via Task Scheduler. Updates: manual check, no auto-install. Privacy: "no telemetry". About: version, licences. |
| 20 | Update-channel opt-in (early access) | Shot | Settings | later | declined | Adds a second channel and background network use. Revisit after 1.0. |
| 21 | Promotional banner for a third-party product | Shot | none | none | declined | Violates "no ads, no bundled software". |
| 22 | Pro/upgrade locks and sidebar issue-count badges | Shot | none | none | declined | No tiers. Counts only after the user runs a scan, as neutral numbers. |
| 23 | Usage-data sharing options (pre-ticked) | Shot | none | none | declined | No telemetry. |

## 2. Features from the earlier prototype, not yet seen in a screenshot

| # | Feature | Source | Module | Phase | Status | Notes and safeguards |
| --- | --- | --- | --- | --- | --- | --- |
| 24 | Rules as data files (`rules/*.toml`): id, label, category, default on/off, folders, patterns, flags | Folder | Rules engine | 2.5 | planned | fluxCare's own TOML format and own rule content. |
| 25 | Operations: delete files, delete folders, delete if older than N days, recurse, remove self, remove empty folders | Folder | Rules engine | 2.5 | planned | Recoverable deletion first. |
| 26 | Folder variables (temp, local app data, program data, user folders, Known Folders) | Folder | Rules engine | 2.5 | planned | Resolve with windows-rs Known Folders. An unresolved variable skips the rule; never guess. |
| 27 | Scope guard: every finding must lie inside its rule's own folders | Folder | Safety layer | 2.5 | planned | Plus canonicalise, reject traversal, junction/symlink guard, revalidate before acting. |
| 28 | Unreadable items counted and shown | Folder | CareClean | 3 | planned | Never silently ignored. |
| 29 | Dry-run (`--scan`) listing what would be removed | Folder | Rules engine | 2.5 | planned | Deletes nothing. |
| 30 | Size text in B, KB, MB, GB (1024 base, one decimal) | Folder | UI | 2.5 | planned | Shared formatter, tested. |
| 31 | Empty Recycle Bin | Folder | CareClean | 3 | planned | Confirm with size. |
| 32 | Clear recent documents and jump lists | Folder | CareClean | 3 | needs verification | |
| 33 | Clear clipboard | Folder | CareClean | 3 | needs verification | Confirm first. |
| 34 | Flush DNS cache | Folder | CareRepair | 8 | needs verification | Admin. |
| 35 | Clear Windows event logs | Folder | CareRepair | 8.5 | needs verification | Owner-approved. Admin, typed confirmation, warn about losing diagnostics. |
| 36 | Clear Office recent-file lists, last-visited lists | Folder | CareClean | 3 | needs verification | Registry reads only; changes go through the backup path. |
| 37 | Wipe free space | Folder | CareRepair | 8 | needs verification | Owner-approved. Slow, writes a lot to disk. Typed confirmation, cancel at any time, warn on SSDs. |
| 38 | SSD TRIM | Folder | CareRepair | 8 | needs verification | Owner-approved. Only on SSD volumes. |
| 39 | Saved network passwords and credentials | Folder | CareRepair | 8.5 | needs verification | Owner-approved. List names only (never passwords), per-item selection, typed confirmation, cannot be undone. |
| 40 | Environment PATH check | Folder | CareRepair | 8 | needs verification | Report broken entries; edit only after approval, with backup of the old value. |
| 41 | Windows Disk Cleanup launcher | Folder | CareClean | 3 | needs verification | Launch the built-in tool with the user's approval. |
| 42 | Browser database operations (cookies, history, sessions, last-download path) | Folder | CarePrivacy | 4 | planned | Implemented with the user's own SQLite and LevelDB handling; backup before change. |

## 3. Master-plan features (unchanged)
Overview with real CPU, memory, disk, Windows version (Phase 2); cleaning history; SFC and DISM, Windows Update status (Phase 8); installers, checksums, security audit (Phase 9). See `docs/architecture.md`.

## 4. Safeguards for risky tools
Applies to registry, services, scheduled tasks, context menu, wipe, TRIM, credentials, network passwords, event logs and PATH:
1. User-started only. Never automatic, never scheduled by default.
2. Scan or list first; show every item and what will change.
3. Back up before changing (`.reg` export or setting snapshot); keep a restore list.
4. Explicit confirmation per tool; typed confirmation for credentials, wipe, registry and event logs.
5. Admin rights requested only for the tool the user starts (UAC prompt); the app itself runs as the current user.
6. Local operation log of what changed.
7. No performance promises; plain wording about risk.
8. Protected items (critical services, system keys, system folders) are blocked, not just warned about.
9. Tests run only against temporary directories and a test registry hive or key path, never against real user data.

## 5. Screenshots still wanted
Custom Clean > Configure dialog; one expanded Junk category and a scan result; Health Check results; Cloud Drive Cleaner; Registry tab scrolled to the end; Settings > General, Menu and Scheduling; Help; any tools screen (wipe, restore). They will move rows 11, 32 to 41 from "needs verification" to "planned" or "declined".
