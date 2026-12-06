# fluxCare feature matrix

Where each planned feature comes from, where it lives in fluxCare, and how risky it is.

**Source:** `Plan` = master build plan. `Shot` = seen in a CCleaner 7 screenshot (20 screens reviewed). `Folder` = the earlier prototype in `New folder` (features only). **Status:** `planned`, `needs verification` (not yet seen in a screenshot), `needs decision`, `declined`.

**Rules for using the references.** fluxCare implements features, not CCleaner's look or assets. It uses its own rule format and rule content, its own wording, the fluxCare design system and its own layout. Nothing from the decompiled prototype data (rule file, strings, palette, operation tables) is copied. Ads, Pro lock badges, upgrade buttons, issue-count badges and usage-data sharing are not carried over.

**Owner decision (recorded):** the registry cleaner, free-space wipe, SSD TRIM, saved-credential and network-password deletion, and event-log clearing are allowed. They keep the safeguards in the last section.

## 1. Features seen in screenshots

| # | Feature | Source | Module | Phase | Status | Notes and safeguards |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Combined health scan ("nothing is cleaned without asking") | Shot | Overview | 2, 3 | planned | Summary of clutter found; no auto-apply. |
| 2 | Junk categories tree: Windows, Applications, System, Multimedia, Utilities, Windows Store, AI Tools, Advanced, Internet | Shot | Clean | 2.5, 3 | planned | Tri-state tree; categories come from rules files; "AI Tools" and "Advanced" off by default. |
| 3 | Select all, "N selected", refresh, configure, scan, clean | Shot | Clean | 3 | planned | Configure = rule options (which folders, age limits). |
| 4 | Explainer pane before first scan | Shot | Clean | 3 | planned | Own copy. |
| 5 | Detect installed browsers; per-browser expandable items | Shot | Privacy | 4 | partly done | Chrome, Edge, Brave, Vivaldi (all profiles) and Firefox found automatically; only installed ones shown; warns if a browser is open and never closes it. Cache, cookies and history done. Opera, Thunderbird, Firefox history, sessions and download paths still to do. Passwords, bookmarks and extensions are never touched. |
| 6 | Registry issue classes: Application Paths, Browser Helper, Firewall Rules, Fonts, Help Files, Installers, Interface, Invalid File Extensions, Missing Shared DLLs, MUI Cache, more not yet seen | Shot | Registry | 8.5 | partly done (4 of 14 checks: App Paths, startup entries, Fonts, MuiCache; the rest are listed as "not available yet") | Owner-approved. Preview each key, `.reg` backup first, keep and list last 5+ backups, restore button, never automatic, no speed claims. Default off. |
| 7 | Installed apps list: search, sort by name, install date, usage, size; multi-select; row menu | Shot | Uninstall | 6 | done | Searchable, sortable list from the Uninstall registry keys (name, company, installed date, size as reported by the program). No usage column: Windows does not record it reliably. Updates and system components hidden. Microsoft Store apps not listed yet. |
| 8 | Uninstall permanently | Shot | Uninstall | 6 | done | Starts the program's own uninstaller (Windows asks for administrator rights itself). Then checks the user and shared data folders for folders named like the program and moves ticked ones to the Recycle Bin. Install folders are reported, never removed. Microsoft PC Manager and fluxCare are protected. |
| 9 | Uninstall temporarily | Shot | Uninstall | later | needs decision | Needs archive and restore of an app. Risky. Not planned until you decide. |
| 10 | Duplicate finder: all drives or chosen folders; duplicate and hidden files | Shot | Storage | 7 | done | Drive, user folder or a folder chosen in Windows' picker. Size, then a sample hash, then a full hash, then a byte-for-byte check, so a hash collision can never pair two different files. Windows and program folders are not searched; links are not followed. Read-only scan; review; the oldest copy is kept by default; at least one copy of every group always stays (enforced in Rust); Recycle Bin only; changed files are refused; log in storage-removed.log. |
| 11 | Cloud drive cleaner | Shot (menu only) | Storage | n/a | declined (owner, 2026-12-06) | Skipped by the owner. |
| 12 | Active, sleeping and excluded apps with impact High, Medium, Low; sleep, activate, activate all | Shot | Monitor | later | declined (owner, 2026-12-06) | Skipped by the owner. No sleep, activate or app blocking. |
| 13 | Startup apps: name, publisher, path, on/off | Shot | Startup | 5 | done | Run keys (user, all users, 32-bit) and Startup folders; on/off uses Windows' own StartupApproved switch, so nothing is deleted and switching back restores it; each change logged with the previous value. All-users entries need administrator rights. |
| 14 | Scheduled tasks list with enable/disable | Shot | Startup | 5 | done | Lists tasks that run at sign-in or startup, read through Task Scheduler. Windows' own tasks (Microsoft\Windows) are not listed. Switched with `schtasks /Change`, never deleted; changes are logged with a Restore list. Some tasks need administrator rights. |
| 15 | Context menu entries by type (Directory, Desktop background, File) with enable/disable | Shot | Startup | 5 | partly done | Shell-extension add-ons for Files, Folders and Folder background, switched through Windows' blocked-extensions list for the current user (no admin). Static menu verbs (such as Open with Code) are not listed yet. Logged, with Restore. |
| 16 | Windows services list: name, publisher, startup type toggle | Shot | Services page | 3.5 | done | Lives on its own Services page, not under Startup. Admin required; critical services are blocked. |
| 17 | Software updater: outdated, up to date, skipped; current vs new version; importance; update one or all | Shot | Update | 10 | partly done (list and update one app; no "update all", no skipped list) | Needs network. User-started, via `winget`; every update is listed first and confirmed. All features free, no Pro. |
| 18 | Driver updater: outdated, up to date, skipped; categories; restore previous version; filter | Shot | Drivers | 10 | partly done (read-only list on the Update page; no updates, no restore) | Read-only list first (name, version, date). Updates only through Windows Update or the maker's signed package; restore point before any change; restore previous version. All free, no Pro. |
| 19 | Settings tabs: General, Menu, Scheduling, Updates, Privacy, About, Help | Shot | Settings | each phase | planned | Scheduling off by default, opt-in, via Task Scheduler. Updates: manual check, no auto-install. Privacy: "no telemetry". About: version, licences. |
| 20 | Update channel: stable or early access, manual or automatic check | Shot | Settings | 10 | planned (owner, 2026-12-06) | Opt-in and off by default; the check only asks for the latest version number and sends nothing about your PC. No Pro. |
| 21 | Promotional banner for a third-party product | Shot | none | none | declined | Violates "no ads, no bundled software". |
| 22 | Pro/upgrade locks and sidebar issue-count badges | Shot | none | none | declined | No tiers. Counts only after the user runs a scan, as neutral numbers. |
| 23 | Usage-data sharing options (pre-ticked) | Shot | none | none | declined | No telemetry. |

## 2. Features from the earlier prototype, not yet seen in a screenshot

| # | Feature | Source | Module | Phase | Status | Notes and safeguards |
| --- | --- | --- | --- | --- | --- | --- |
| 24 | Rules as data files (`rules/*.toml`): id, label, category, default on/off, folders, patterns, flags | Folder | Rules engine | 2.5 | done (dry-run) | fluxCare's own TOML format and own rule content. |
| 25 | Operations: delete files, delete folders, delete if older than N days, recurse, remove self, remove empty folders | Folder | Rules engine | 2.5 | done (dry-run) | Recoverable deletion first. |
| 26 | Folder variables (temp, local app data, program data, user folders, Known Folders) | Folder | Rules engine | 2.5 | done (dry-run) | Resolve with windows-rs Known Folders. An unresolved variable skips the rule; never guess. |
| 27 | Scope guard: every finding must lie inside its rule's own folders | Folder | Safety layer | 2.5 | done (dry-run) | Plus canonicalise, reject traversal, junction/symlink guard, revalidate before acting. |
| 28 | Unreadable items counted and shown | Folder | Clean | 3 | planned | Never silently ignored. |
| 29 | Dry-run (`--scan`) listing what would be removed | Folder | Rules engine | 2.5 | done (dry-run) | Deletes nothing. |
| 30 | Size text in B, KB, MB, GB (1024 base, one decimal) | Folder | UI | 2.5 | done (`format.js`, CLI formatter) | Shared formatter, tested. |
| 31 | Empty Recycle Bin | Folder | Clean | 3 | planned | Confirm with size. |
| 32 | Clear recent documents and jump lists | Folder | Clean | 3 | needs verification | |
| 33 | Clear clipboard | Folder | Clean | 3 | needs verification | Confirm first. |
| 34 | Flush DNS cache | Folder | Repair | 8 | done | Runs `ipconfig /flushdns` from System32 after confirmation. Admin. |
| 35 | Clear Windows event logs | Folder | Repair | 8.5 | done (Application, System, Setup; the Security log is never offered; typed CLEAR) | Owner-approved. Admin, typed confirmation, warn about losing diagnostics. |
| 36 | Clear Office recent-file lists, last-visited lists | Folder | Clean | 3 | needs verification | Registry reads only; changes go through the backup path. |
| 37 | Wipe free space | Folder | Repair | 8 | done | Owner-approved. Slow, writes a lot to disk. Typed confirmation (WIPE), cancel at any time, SSD warning. Writes zero files into a `fluxCare-wipe` folder on the drive, always leaves a reserve (2 GB or 2%), and removes its folder when it ends, stops or fails. |
| 38 | SSD TRIM | Folder | Repair | 8 | done | Owner-approved. Only on SSD volumes (checked through the drive's seek-penalty flag); runs `defrag X: /L`. Admin. |
| 39 | Saved network passwords and credentials | Folder | Repair | 8.5 | done (names only through CredEnumerate; typed DELETE) | Owner-approved. List names only (never passwords), per-item selection, typed confirmation, cannot be undone. |
| 40 | Environment PATH check | Folder | Repair | 8 | not started (moved to a later Repair update) | Report broken entries; edit only after approval, with backup of the old value. |
| 41 | Windows Disk Cleanup launcher | Folder | Clean | 3 | needs verification | Launch the built-in tool with the user's approval. |
| 42 | Browser database operations (cookies, history, sessions, last-download path) | Folder | Privacy | 4 | planned | Implemented with the user's own SQLite and LevelDB handling; backup before change. |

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



## 6. Added by the owner during Phase 3 (features only, not yet scheduled)

### Task Manager features (Processes and Services)
Source: Windows Task Manager, which the owner asked to match feature for feature. fluxCare writes its own UI and wording.

| # | Feature | Module | Status | Safeguards |
| --- | --- | --- | --- | --- |
| 60 | Processes list: name, PID, status, CPU, memory, disk, network, user, command line, publisher; group apps / background / Windows processes | Processes | done (3.5) except network and command line | Apps have a visible window; Windows processes live under the Windows folder or are protected. Status shows Not responding. Disk is read plus write per second. Per-process network use needs system-level tracing (ETW) and is not shown. |
| 61 | Sort, search and filter; per-process details (path, parent, threads, handles, start time) | Processes | done (3.5) | Threads, handles, priority and CPUs shown for the selected process. |
| 62 | End task (one process or a process tree) | Processes | done (3.5) | User-started, confirmation naming the process, critical system processes blocked, never automatic. |
| 63 | Set priority, set affinity, open file location, copy path | Processes | done (3.5) | Right-click or the row menu. Confirmation dialog; critical processes blocked; identity re-checked by pid and start time; real-time priority is not offered; changes are logged and last until the program closes. |
| 64 | Services list: name, display name, PID, status, start type, description, account | Services | done (3.5) | Read-only first. |
| 65 | Start, stop, restart a service; change start type (automatic, delayed, manual, disabled) | Services | done (3.5) | Needs administrator rights (UAC only for this tool); critical services blocked; setting snapshot before a change; restore list. |
| 66 | Open Services / Event Viewer links, go to the service's process | Services | done (3.5) | Opens only the two fixed Windows tools. Go to its process selects it on the Processes page. |
| 67 | Performance graphs (CPU, memory, disk, network, GPU) | Monitor | done (7) except GPU | Live charts with two minutes of history, read from Windows' performance counters and adapter counters, plus the top processes by CPU and memory. GPU use is not shown yet. A reading Windows does not give shows as a dash. |

### Microsoft PC Manager features
Source: the Microsoft PC Manager app. This is a feature reference only: fluxCare does not copy its assets or text, and **will not install, change or remove Microsoft PC Manager on this PC without asking the owner first.**

| # | Feature | fluxCare module | Status | Notes |
| --- | --- | --- | --- | --- |
| 70 | Boost: free memory and clear temporary files in one step | Clean + Monitor | needs decision | Memory "boost" gives little real benefit and is easy to oversell. Proposal: show what uses memory (Processes) and offer the Clean rules; no memory-trimming claims. |
| 71 | Deep cleanup (Windows Update leftovers, old installers, recycle bin, thumbnails) | Clean | partly done | Rules for thumbnails, update downloads exist; more rules planned. |
| 72 | Storage Manage: large files, big apps, folder sizes | Storage | done (7) except big apps | Folder sizes and the largest files with a size filter, scans can be stopped. Files can go to the Recycle Bin from Large files after a preview and confirmation; only files the last scan found, never protected or system folders. Big apps: use Uninstall, which sorts by size. |
| 73 | Process management: list and end tasks | Processes | planned | See row 60 to 63. |
| 74 | Startup apps: turn entries on or off | Startup | done (Phase 5, apps only) | |
| 75 | Health check: summary of issues | Overview | planned | Combined, honest summary; no fear wording. |
| 76 | Browser protection (reset homepage and search) | Privacy | needs decision | Only a read-only check of browser settings is proposed. |
| 77 | Pop-up management | n/a | declined | Intrudes on other apps and is outside fluxCare's scope. |
