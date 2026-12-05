# fluxCare UI mockups: brief for Claude Design

Paste everything below the line into a new Claude Design project (claude.ai/design). Attach or select the **fluxCare** design system (https://claude.ai/artifact/Dj1xjCEtMDjPfF3kka4YmX) so the mockups use its tokens, logo files and components.

---

## What to make

High-fidelity desktop mockups for **fluxCare**, a free, open-source Windows maintenance app. Tagline: **Your PC. In Good Health.** It helps everyday Windows users free space, protect privacy and tidy startup without being pushed, scared or sold to. The feeling: calm, honest, in control. The app always explains before it acts.

Make one canvas per screen listed below, at **1100 x 720** (the app's default window), in the **light theme**. Then repeat the shell, Overview and Clean results screens in the **dark theme**. Add one narrow version (860 x 560, the minimum window) of the Clean results screen.

## Design system (use it exactly)

**Colour tokens**

| Role | Light | Dark |
| --- | --- | --- |
| Page | #FFFFFF | #005195 |
| Cards, panels, sidebar | #EEF5FB | #003D74 |
| Headings | #005195 | #FFFFFF |
| Body text | #546978 | #B6CBEA |
| Captions, helper text | #546978 | #96D8E7 |
| Card borders, dividers (decoration only) | #96D8E7 | #546978 |
| Control borders (inputs, checkboxes, outline buttons) | #546978 | #96D8E7 |
| Primary button fill / text | #005195 / #FFFFFF | #0E92D0 / #00213A |
| Primary hover | #003D74 | #3AA8DC |
| Nav hover | #DCEBF7 | #0A4F8A |
| Active nav item fill / text | #005195 / #FFFFFF | #0E92D0 / #00213A |
| Focus ring (2 px) | #0E92D0 | #96D8E7 |

Status colours: danger #E34A49 (text on it #1A0505), success #49C38F, warning #F7D046 (text on it #00213A). Status colours are **fills and icons only**, always with an icon and a text label; the label itself is in body or heading colour. Orange #F7921E and purple #7B5FE0 are for charts only. Add no other colours.

**Type:** Katagami for all text, Katagami Round for headings, **weight 400 everywhere**. No bold; emphasis comes from size, colour and fills. Compact scale: page title 20/26, section title 15/22, body 14, table cells and controls 13/20, captions 12/16, badges 11/18. Left aligned. Sentence case.

**Shape and spacing:** spacing 4, 8, 12, 16, 20, 24, 32, 40 px. Cards 16 px padding, 1 px border, **no shadow**. Page padding 32 px, section gaps 24 px. Radius 4 px inputs and tags, 8 px buttons and cards, 12 px dialogs, full for pills. The only shadow is on toasts.

**Icons:** Lucide, 20 px, outline, coloured like the text next to them. Sidebar icons: layout-dashboard (Overview), brush-cleaning (Clean), eye-off (Privacy), rocket (Startup), package-x (Uninstall), hard-drive (Storage), activity (Monitor), cpu (Processes), cog (Services), wrench (Repair), settings (Settings).

**Logo:** the supplied horizontal lock-up, top-left in the sidebar, at least 160 px wide, no panel behind it. Brand-deep logo on the light sidebar; white logo on the dark sidebar. Never stretch, recolour by hand, shadow or centre it.

**Components:** Flowbite patterns, restyled with the tokens above: sidebar, tabs (underline), cards, buttons (primary, secondary outline, danger), badges (pill, 1 px border), checkboxes with an indeterminate state, radio cards, tables with sortable headers, progress bar, toast, modal dialog.

## App shell (every screen)

- Sidebar 248 px wide on the left: logo; navigation **Overview, Clean, Privacy, Startup, Uninstall, Storage, Monitor, Processes, Services, Repair**, then **Settings**; one caption line at the bottom: "Your PC. In Good Health."
- No badges in the list. The active item uses the active fill.
- Content area to the right, max width 880 px (wider for tables).
- No promotional banners, upgrade buttons, "Pro" locks or red issue-count badges anywhere.

## Screens

1. **Overview.** Page title "Overview" and the line "Readings from this PC. Nothing here is sample data." Cards in a two-column grid: Windows (edition, version, build, architecture, running for); Device (manufacturer, model, BIOS version); Processor (model, logical processors, live CPU-use bar with the percentage as text); Memory (use bar, installed, in use, available). A full-width Storage card with one bar per drive ("212 GB free of 476 GB", drive type, file system; a neutral "Low free space" pill when under 10 percent). Then "This app" (name, version) and "Our commitments" (free and open source; no ads or bundled software; no telemetry; nothing deleted without a preview and your confirmation).

2. **Clean: before analysis.** Title "Clean", subtitle "Find temporary files and caches, review exactly what is found, then remove only what you approve." Underline tabs: **Files** (active) and **Registry**. Clean has no browser tab: browser data is cleaned only in Privacy. Below, two columns:
   - Left panel "What to check": "Select all" checkbox (indeterminate) with "4 of 7 selected"; category rows **Windows**, **System**, **Applications**, each a tri-state checkbox, a "2 of 3" count and an expand chevron. Show Windows expanded: rules with checkboxes and a one-line description, e.g. "Temporary files (your account)", "Thumbnail and icon cache", "Program crash dumps" with a "Medium risk" pill, unticked.
   - Right card "How cleaning works": four numbered steps (tick what to check; Analyze changes nothing; review paths and sizes; Clean and confirm, Recycle Bin by default) and a "When cleaning" radio pair: "Move to the Recycle Bin (recommended)" (selected) and "Delete permanently (cannot be undone)".
   - Bottom action bar pinned to the window bottom across the content area: left "4 of 7 selected" with the caption "Analyzing changes nothing on your PC."; right a secondary "Analyze" button (search icon) and a disabled primary "Clean" button.

3. **Clean: analyzing.** Same layout; the right card is titled "Analyzing" with a progress bar labelled "Thumbnail and icon cache (312 of 1,240)" and a secondary "Stop" button. Checkboxes are disabled.

4. **Clean: results.** Right card "Analysis results" with the caption "Nothing has been removed yet." A table with sortable headers **Name**, **Items**, **Size** (Size sorted, largest first). Category rows (tinted, expandable) with totals, then rule rows indented with a checkbox, item count and size, e.g. Windows 1,120 items 257.9 MB: Temporary files (your account) 1,089, 240.9 MB, with a "3 notes" pill and an expand chevron; Thumbnail and icon cache 31, 17.0 MB. Applications: npm download cache 2,601, 128.0 MB. System: Windows Error Reporting (all users) 25, 26.0 MB. Expand one rule to show its file paths with sizes and a note such as "3 items could not be read (in use or no permission)." Bottom bar: "411.9 MB (3,746 items) selected", caption "Review the list, then choose Clean.", buttons "Analyze again" and a primary "Clean".

5. **Clean: confirm dialog.** Modal over the results: title "Move to the Recycle Bin?", text "Move 3,746 items (411.9 MB) from 4 rules to the Recycle Bin? You can restore them from there until you empty it." Buttons "Cancel" (secondary) and "Move to Recycle Bin" (danger fill).

6. **Clean: result.** A "Result" card: "3,740 items moved to the Recycle Bin (411.2 MB). 6 items could not be removed." Caption "Space is freed when you empty the Recycle Bin." Per-rule lines, an expandable "Could not be removed (6 items)" list with reasons, and a "Recent cleans" card with date, count, size and mode. A success toast at the bottom right: check icon, "Done", and the summary.

7. **Privacy (future design, Phase 4).** Title "Privacy". One results table grouped by **what** (Temporary internet files, Cookies, Browsing history), each expandable to one row per detected browser (Edge, Chrome, Firefox) with a browser name, item count and size, plus a one-line plain explanation per group. Cookies and history are **unticked by default** with a note that signing out of sites will follow. A neutral notice when a browser is open: "Close Microsoft Edge to clean its data." Same bottom action bar.

8. **Startup (future design, Phase 5).** Underline tabs: Startup apps, Scheduled tasks, Context menu (Services has its own page). A table of toggle rows: app name, publisher, path (caption), an on/off switch and a row menu. A note: "Your original settings are saved before each change, so you can restore them."

9. **Processes.** Title "Processes", subtitle "Programs and background tasks running now. Readings are live; nothing here is sample data." Toolbar: a search box with a search icon ("Search by name, PID, user or path") and a danger "End task" button (x icon), disabled until a process is selected. A status line: "186 of 214 processes, 6.2 GB of memory in use by them." A bordered, scrolling table with a sticky tinted header and sortable columns **Name**, **PID**, **CPU**, **Memory**, **User** (Memory sorted, largest first, chevron on the active column). Compact rows; the selected row uses the nav-hover fill. Windows' own processes (and fluxCare itself) carry a neutral "Protected" pill and cannot be ended. Below the table, one line for the selection: "Selected: msedge.exe (11240), C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", or for a protected one, "csrss.exe is needed by Windows (or by fluxCare), so it cannot be ended here." A caption: "CPU is the share of the whole processor since the last reading. Disk and network use per process are not shown yet." Readings refresh every 3 seconds; there is no auto-end, no "speed up" button and no kill-all. Also show the confirm dialog: "End this program?", "End msedge.exe (process 11240)? Unsaved work in it will be lost. Windows may restart some programs on its own.", buttons "Cancel" and "End task" (danger).

10. **Services.** Title "Services", subtitle "Windows services and their settings. Changing one needs administrator rights and your confirmation." Toolbar, all controls 40 px high and in line: a search box ("Search by name or description"), a select "All services / Running / Stopped" with a fluxCare chevron, and a secondary "Refresh" button (refresh icon). Status line: "1 shown. 137 of 307 services are running." A bordered, scrolling table with a sticky tinted header: **Name**, **Status** (Running, Stopped, Starting…), **Start type** (Automatic, Automatic (delayed), Manual, Disabled), **PID** (right aligned, "-" when stopped). Critical services carry a "Protected" pill. Below, a detail card for the selected service: its name as the title, its description (or "No description."), a small fact list (Name, Runs as, Program path), and, for protected services, the line "Windows needs this service, so fluxCare will not stop or change it." The action row sits under a divider in two groups split by a thin vertical rule: **Start** (play icon), **Stop** (square icon), **Restart** (rotate icon) as secondary buttons, disabled when they do not apply; then a "Start type" label, a select and a primary "Apply" button. Footer caption: "Starting, stopping and changing services needs administrator rights. If Windows refuses, start fluxCare as administrator." Show the confirm dialog for Stop: "Stop service?", "Stop Print Spooler? Programs that use it may stop working until it is started again.", buttons "Cancel" and "Stop" (danger); and for a start-type change: "Change Print Spooler from Automatic to Disabled? You can change it back at any time."

11. **Settings.** Cards: Appearance (radio cards: Match system, Light, Dark), Privacy ("fluxCare sends no telemetry, makes no network connections and uploads nothing. Logs stay on this PC."), About (version, licences).

## Voice

Plain, calm and direct. Say what will be removed and why. Use numbers only as measurements. Never use "boost", "turbo", "supercharge", "your PC is at risk" or alarming issue counts. Say "moved to the Recycle Bin", not "deleted", when it can be undone. Sample numbers in these mockups are illustrative only.

## Do not

- Copy CCleaner or any other cleaner's layout, illustrations, icons, colours or wording. fluxCare uses only its own design system.
- Add ads, upsells, "Pro" or upgrade buttons, health scores, or red problem counts.
- Use bold, gradients, drop shadows on cards, decorative illustrations, emoji or extra colours.
- Pre-tick risky items (crash dumps, update downloads, cookies, history, registry).

## Accessibility

Text at least 4.5:1 on its background in both themes (3:1 for control borders and focus rings). Status is never colour alone. Click targets at least 40 px for buttons and 32 px for dense table rows. A visible 2 px focus ring on one focused control per screen.
