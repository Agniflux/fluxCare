# fluxCare security audit (Phase 9, first release)

Scope: the code in this repository at the Phase 9 commit. This is a review by
the maintainers' tooling and by reading the code, not an outside audit. What
was checked and what was not is stated plainly.

## 1. Web view and IPC
- **Commands:** 49. `scripts/check-commands.mjs` (part of `npm run build` and CI) fails if a command is missing from `build.rs`, `lib.rs` or `capabilities/default.json`, if the capability grants anything but `core:default` and `allow-*` entries, or if `ipc.js` calls a command that does not exist.
- **No generic plugins:** no fs, shell, opener, http or dialog plugin is installed. The web view cannot read a file, start a program or open a URL by itself.
- **No program or path from the page:** repair tools, event logs and process tools take an id from a fixed list; the page never supplies a program, an argument or a registry path. Paths that do come from the page (Storage removals, Uninstall leftovers) are accepted only if the last scan in Rust found them.
- **CSP:** `default-src 'self'`, no inline script, no remote origins, no `unsafe-eval`. `connect-src` allows only Tauri's IPC. `npm run build` rejects `innerHTML`, remote URLs and framework imports.

## 2. Changes to the PC and their safeguards
| Area | Safeguards |
| --- | --- |
| Clean, Privacy, Storage, Uninstall leftovers | Scan first, exact list shown, protected-path policy, canonical paths, links never followed, revalidated right before acting, Recycle Bin, local log. Storage always keeps one copy of a duplicate. |
| Processes, Services | Identity checked by process id and start time; critical processes and services blocked; user confirmation; nothing ended automatically. |
| Startup, tasks, menu add-ons | Only Windows' own on/off switches change; nothing is deleted; every change logged with the previous value and listed for restore. |
| Registry | Four fixed places only; entry offered only if its file is certainly missing; re-checked before removal; `.reg` backup of every key first (change aborts if a backup fails); typed `REGISTRY`; restore list (20 kept). |
| Repair tools | Fixed Windows programs by full System32 path with fixed arguments; administrator checked; one tool at a time; can be stopped. |
| Free-space wipe | Typed `WIPE`; writes only into its own `fluxCare-wipe` folder; always leaves a reserve; folder removed when it ends, stops or fails; folder name checked before any removal. |
| Event logs, saved credentials | Typed `CLEAR` / `DELETE`; Application, System and Setup only (Security log never offered); credentials listed by name, secrets never read; ids checked against a fresh list. |

## 3. Programs fluxCare starts
sfc, dism, ipconfig, defrag, reg, wevtutil and schtasks, all by full path under `%SystemRoot%\System32` (schtasks was changed from a bare name during this audit). Windows' own `services.msc`, `eventvwr.msc`, the Windows Update Settings page and Explorer are opened with the shell. Uninstallers are started from the command Windows records for an app the user chose in the list. `cmd` appears only in tests.

## 4. Unsafe code
About 70 `unsafe` blocks, all calls into Windows APIs through `windows-rs`, each with a `SAFETY:` note (two test helpers were annotated during this audit). Not independently fuzzed.

## 5. Network and data
No network code and no HTTP crate in the dependency list. No telemetry, accounts or update check. Logs and backups stay under `%LOCALAPPDATA%\fluxCare`.

## 6. Dependencies
- `npm audit`: 0 known vulnerabilities (dev tooling only; nothing from npm ships in the app).
- Rust: `cargo audit` and `cargo deny` are **not installed here and were not run**. Run `cargo audit` before tagging a release (listed in `docs/release.md`).

## 7. Known limitations
- Installers are not code-signed, so Windows SmartScreen may warn.
- No automatic updates (Phase 10).
- The security contact in `SECURITY.md` is still a placeholder.
- Installers were not built or installed on a clean machine from this session.
- Destructive tools (wipe, registry removal, log clearing, credential deletion, SFC/DISM repair) were tested in code against temporary folders and a test registry key, but not run against real data here.
