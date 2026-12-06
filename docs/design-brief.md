# fluxCare design brief

Status: draft 1 for Phase 2 onward. Sources: the fluxCare design system (colour, type, spacing, logo rules), the master build plan, and a feature review of CCleaner 7 screenshots (features only, see section 12).

## 1. Product and audience
**fluxCare** is a free, open-source Windows maintenance app. Tagline: **Your PC. In Good Health.**
Audience: everyday Windows users who want to free space, protect privacy and tidy startup, without being pushed, scared or sold to. Secondary: technical users who want to see exactly what a tool will touch.
Feeling to create: calm, honest, in control. The app explains before it acts.

## 2. Principles
1. **Understand before cleaning.** Show the list and the reason before any action.
2. **Safety before optimisation.** Destructive actions use a plain confirm step. Prefer the Recycle Bin and backups.
3. **User control.** Preview, approve, undo where possible, and a visible log.
4. **Quiet surfaces.** Clear labels, no decorative noise, no excessive animation.
5. **Real data only.** Never show mock system information as a real measurement.
6. **No pressure.** No ads, no upsells, no tiers, no alarming issue counts, no telemetry.

## 3. Voice and copy
- Plain, calm, direct. Short sentences, active voice. US English, Oxford comma.
- Sentence case in the interface. Title Case for document titles.
- Say what will be removed and why. Give numbers only when measured.
- Avoid hype and fear: "boost", "turbo", "supercharge", "magically faster", "your PC is at risk".
- Never promise performance gains from registry changes.

| Good | Avoid |
| --- | --- |
| "Remove 1.2 GB of temporary files? Each item is listed with its reason." | "Turbocharge your PC in one click!" |
| "Moved to the Recycle Bin. You can restore them from there." | "Cleaned!" |
| "This needs administrator rights. Windows will ask you." | (silent elevation) |

## 4. Brand
- Spelling: **fluxCare** (flux lowercase, C uppercase) everywhere, including code strings and docs.
- Logo files live in `src/assets/brand/`: horizontal lock-up (default), vertical lock-up (narrow or centred layouts), mark alone (app icon, favicon, tight corners).
- Use the supplied files only. Do not redraw, stretch, shadow, gradient or recolour the mark or wordmark separately. Keep mark and wordmark together in lock-ups.
- Place on the page or sidebar surface only, with no panel behind it. Light theme: the brand-deep logo (`fluxcare-horizontal.svg`, 7.3:1 on the sidebar). Dark theme: the white logo (`fluxcare-horizontal-white.svg`, 10.9:1), owner-approved 2026-12-05. It is the supplied file with its single fill set to white; replace it if the brand owner supplies an official reverse lock-up.
- Clear space: the wordmark's x-height on all sides of a lock-up; a quarter of the mark's height around the mark alone (to confirm, as in the design system). Minimum sizes: horizontal 160 px wide, vertical 96 px tall, mark alone 24 px.
- One logo per view. Top-left in headers; never centred in running content.

## 5. Colour
Palette (design system, Agniflux core). Do not add a colour without a token.

| Token | Value | Use |
| --- | --- | --- |
| `--brand-primary` | `#0E92D0` | Highlights, primary action in dark theme, focus ring in light theme |
| `--brand-deep` | `#005195` | Headings, primary button in light theme, dark-theme page |
| `--neutral-steel` | `#546978` | Body text and icons in light theme |
| `--brand-mist` | `#B6CBEA` | Dark-theme body text |
| `--brand-sky` | `#96D8E7` | Light-theme borders, dark-theme accent text |
| `--status-danger` | `#E34A49` | Errors: fill or icon, always with a label |
| `--status-success` | `#49C38F` | Success: fill or icon only, never text |
| `--status-warning` | `#F7D046` | Warnings: fill only, with `--on-warning` text |
| `--accent-orange` | `#F7921E` | Charts only. Fill or icon, never text |
| `--accent-purple` | `#7B5FE0` | Charts only. Fill or icon, never text |
| `--on-danger` | `#1A0505` | Text on a danger fill (5.0:1) |
| `--on-warning` | `#00213A` | Text on a warning fill (11.0:1) |

Theme mapping:

| Role | Light | Dark |
| --- | --- | --- |
| `--surface-page` | `#FFFFFF` | `#005195` |
| `--surface-tint` (cards, panels) | `#EEF5FB` | `#003D74` |
| `--ink-heading` | `#005195` | `#FFFFFF` |
| `--ink-body` | `#546978` | `#B6CBEA` |
| `--ink-muted` | `#546978` | `#96D8E7` |
| `--ink-accent` | `#005195` | `#96D8E7` |
| `--ink-on-brand` (text on brand-deep fills) | `#FFFFFF` | `#FFFFFF` |
| `--border-subtle` (cards, dividers only) | `#96D8E7` | `#546978` |
| `--border-control` (inputs, checkboxes, toggles, outline buttons) | `#546978` | `#96D8E7` |
| `--action-primary` | `#005195` | `#0E92D0` |
| `--action-primary-hover` | `#003D74` | `#3AA8DC` |
| `--on-action-primary` | `#FFFFFF` | `#00213A` |
| `--nav-hover` (also secondary-button hover) | `#DCEBF7` | `#0A4F8A` |
| `--focus-ring` | `#0E92D0` | `#96D8E7` |

`--action-primary-hover` and `--nav-hover` are derived from the palette (one step darker or lighter), not supplied by the brand document. They are tokens in the design system so they count as palette colours.

Measured contrast (WCAG 2.x ratios, two decimals):

| Pair | Light | Dark |
| --- | --- | --- |
| `--ink-body` on `--surface-page` | 5.72 | 4.87 |
| `--ink-body` on `--surface-tint` | 5.20 | 6.63 |
| `--ink-muted` on `--surface-page` | 5.72 | 5.08 |
| `--ink-heading` on `--surface-page` | 8.04 | 8.04 |
| `--on-action-primary` on `--action-primary` | 8.04 | 4.72 |
| `--on-action-primary` on `--action-primary-hover` | 10.94 | 6.11 |
| `--border-control` on `--surface-page` | 5.72 | 5.08 |
| `--border-subtle` on `--surface-page` | 1.58 | 1.41 |
| `--focus-ring` on `--surface-page` | 3.48 | 5.08 |

Dark-theme body text (4.87) passes with little margin. Do not put `--ink-body` on any dark surface lighter than `#005195`.

Rules:
- Body text 4.5:1 or better on its surface in both themes (3:1 at 24 px and above, and for control borders and focus rings).
- `--border-subtle` fails 3:1 by design. Use it only where the border is decoration (cards, dividers, table rules). Any border that shows where a control is uses `--border-control`.
- Status is never colour alone: pair with an icon and a label. The label is set in `--ink-body` or `--ink-heading`, never in the status colour (danger red is only 3.93:1 on white).
- Success green, warning yellow, orange and purple are fills and icons only, not text. Text on a warning fill uses `--on-warning`; on a danger fill, `--on-danger`.
- Orange and purple accents are reserved for charts.

## 6. Typography
- **Katagami** (Katagami Text) for body and UI text, **Katagami Round** for headings, both at **weight 400 only**, as the design system sets. Bundled locally as Latin subsets (`scripts/build-fonts.py`, SIL OFL 1.1). No remote fonts.
- Scale: page title 22/28, section title 18/24 (both Katagami Round), body 16/24 (400), caption and helper 13/18 (400), table cells 15/22.
- Left aligned, never justified. No decorative or script faces.
- Emphasis comes from size, colour and fills, never from bold. Selected and active states use a fill (`--nav-active-bg`, `--action-primary`).

## 7. Spacing, radius, elevation
- Spacing scale: 4, 8, 12, 16, 20, 24, 32, 40 px (`--space-1` to `--space-10`). Cards use 16 px padding, page padding 32 px, section gaps 24 px.
- Radius: 4 px inputs and tags, 8 px buttons and cards, 12 px dialogs, full for pills.
- Elevation: cards use a 1 px border, not a shadow. The only shadow is `--shadow-toast`, on toasts. Never on cards, logos, icons or text.
- Motion: none by default. Respect `prefers-reduced-motion`.

## 8. Layout and navigation
- Responsive CSS is mobile first: base classes describe the smallest window; `min-[720px]:` and `min-[960px]:` add wider layouts. Desktop-first `max-[...]` variants are not used (`npm run build` rejects them). The window's minimum is 860 x 560, so layouts must also hold up below that, for example when Windows scales text.
- Large screens: data pages are 1000 px wide, 1280 px from 1440 px, 1600 px from 1920 px (Clean: 1200 / 1400 / 1600). Reading pages (Settings, not-built pages) stay at 880 px. fluxCare opens at 1100 x 720 in the desktop layout, or maximized when the screen's work area is smaller than that (`src-tauri/src/window.rs`).
- Window: 1100 x 720 default, 860 x 560 minimum. Sidebar 248 px (208 px below 960 px wide) plus content, max content width 880 px, wider for data tables.
- Sidebar: logo panel, grouped navigation, one-line footer with the tagline. Active item uses `--nav-active-bg`; `aria-current="page"`.
- Current navigation: Overview, Clean, Privacy, Startup, Uninstall, Storage, Monitor, Processes, Services, Repair, Settings. The list has no badges (UI mockups, 2026-12-06); a module not built yet opens an honest "Not available yet" page and shows no sample data.
- **Planned grouping (from Phase 3):** **Clean** (Clean, Privacy, Registry), **Manage** (Startup, Uninstall, Storage), **Maintain** (Monitor, Repair, Update), then Settings. Group labels are small caps text, not collapsible.
- No promotional banners, no upgrade buttons, no count badges that imply problems. A count may appear only as a neutral number of items a user can act on, and only after the user has run a scan.

## 9. Component inventory
Components are Tailwind CSS utility classes following Flowbite patterns (sidebar, card, button, badge, progress, toast, modal, radio card), built by vanilla JavaScript. Flowbite's colour names are mapped to fluxCare tokens in `styles/app.css`, so Flowbite markup renders in fluxCare colours. Flowbite's JavaScript is not loaded; behaviour comes from native elements. Lucide icons are vendored locally.

Built (Phase 1, `src/scripts/components.js`): nav item, page header, card, button (primary, secondary, danger), badge, empty state, option group (radio cards), dialog (confirm), toast (icon plus label), fact list.

To build, with the phase that needs each:

| Component | Used by | Phase |
| --- | --- | --- |
| Tri-state checkbox tree (group, items, "select all", "N selected") | Clean, Privacy | 3 |
| Tab bar (Files / Registry on Clean; browser data lives only in Privacy; startup apps / tasks / context menu) | Clean, Startup | 3, 5 |
| Results table with expandable category rows, size column, file paths | Clean, Storage | 3 |
| Action bar (selection summary left, secondary and primary buttons right) | all scan pages | 3 |
| Progress bar with live item label and cancel | scans | 2.5/3 |
| Toggle row (name, publisher, path, switch, overflow menu) | Startup | 5 |
| Sortable table with search (name, date, size, usage) | Uninstall | 6 |
| Drive and folder picker | Storage duplicates | 7 |
| Gauge and sparkline for CPU, memory, disk (real values only) | Overview, Monitor | 2, 7 |
| Typed-confirmation dialog (user types a word to enable the button) | credentials, wipe, registry | 8.5 |
| Backup and restore list (date, what changed, restore button) | Registry, Startup | 5, 8.5 |
| Inline notice (info, warning, error with icon and label) | everywhere | 2 |

## 10. Key flows
**Scan, review, confirm, result (Clean, Phase 3)**
1. Left: category tree with defaults from the rules. Right: short explanation until a scan exists.
2. Scan: progress with the rule being checked; cancel always available; unreadable folders are counted and listed.
3. Review: categories sorted by size, each expandable to exact paths, sizes and the rule that matched. User can untick any item. Nothing is deleted yet.
4. Confirm: dialog names the count and total size, says items go to the Recycle Bin, and the destructive button is labelled with the action.
5. Result: items moved, items skipped (locked or changed) with reasons, space freed, link to the history entry.
6. History: local log of every action, with a way to open the Recycle Bin.

**Privileged or risky tools (registry, services, wipe, credentials, event logs)**
Scan or list first, preview every item, back up (`.reg` export or setting snapshot), explicit confirm (typed for credentials, wipe and registry), run, show result, offer restore. Admin rights are requested for that tool only.

**Restore:** every reversible change appears in a restore list with date and description.

## 11. Accessibility
- Keyboard: every control reachable, logical tab order, visible 2 px focus ring, skip link to content.
- Screen readers: landmarks (`aside`, `nav`, `main`), `aria-current` on the active route, `aria-live` for toasts, dialogs with labelled titles, tri-state checkboxes expose `mixed`.
- Targets at least 32 px high in dense tables, 40 px for buttons.
- Contrast per section 5. Status uses icon plus label.
- Reduced motion respected; text resizes without clipping down to 200 percent.

## 12. Reference research and what not to copy
A review of CCleaner 7 screens (Health Check, Custom Clean with Junk, Browser and Registry tabs, Uninstaller, Duplicate Finder, Performance Optimizer, Startup Manager with four tabs, Software Updater, Driver Updater, Settings) identified features worth offering. See `docs/feature-matrix.md`.
fluxCare copies **features only**. It does not copy CCleaner's layout, colours, icons, illustrations, copy, rule data or file formats. It also does not copy: the antivirus promo banner, Pro lock badges, upgrade buttons, red issue-count badges, or privacy defaults that share usage data.

## 13. Do and don't
| Do | Don't |
| --- | --- |
| Show exact paths and sizes before acting | Hide items behind "Clean now" |
| Default risky categories to off | Pre-tick registry, credentials or browser data silently |
| Say "moved to the Recycle Bin" | Say "deleted forever" when it is recoverable |
| Use the supplied logo on white | Recolour or place the logo on busy backgrounds |
| Label status with icon and text | Rely on red or green alone |
| Say when a feature needs administrator rights | Elevate the whole app |

## 14. Open questions
1. Official reverse (white) lock-ups from the brand owner, to replace the white logo made from the supplied file.
2. Bengali or other non-Latin text: the bundled Katagami files are Latin only. Rebuild with more ranges if needed.
3. Tagline: this project uses "Your PC. In Good Health."; the design system lists the tagline "Care for your system. Keep things flowing." and the brand line "Your system. In good hands." Confirm which appear in the app and where.
4. Chart colours beyond brand blues, orange and purple (a third or fourth series), if needed.
5. Whether to offer a compact density mode for large tables.
6. Decisions needed on Performance Optimizer, driver updates and temporary uninstall (see the feature matrix).
