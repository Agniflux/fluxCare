# fluxCare architecture

```
styles/app.css           Tailwind source: fluxCare tokens, Flowbite plugin, Katagami @font-face
src/                     Frontend: HTML, vanilla JS ES modules (shipped as-is, no bundler)
  styles/app.css         Built by Tailwind (git-ignored)
  scripts/routes.js      Navigation table and hash parsing (pure, tested)
  scripts/theme.js       System/light/dark preference (pure core, tested)
  scripts/ipc.js         The only bridge to Rust; normalizes errors
  scripts/components.js  DOM builders (button, card, badge, dialog, toast, empty state)
  scripts/views/         One file per page
src-tauri/               Backend: Rust + Tauri 2
  src/commands/          Thin Tauri commands (validate input, call services)
  src/models/            Serializable data types (`system.rs`: OS, CPU, memory, disks, device)
  src/sys/               Read-only Windows API wrappers (windows-rs): cpu, memory, disks, os, registry, known_folders
  src/safety/            Path normalization, protected-path policy, scope and link checks
  src/rules/             Rule format, folder variables, name matching, built-in catalog, dry-run scanner (never deletes)
  src/cli.rs             Read-only command line: fluxcare --list-rules, --scan
  rules/                 Built-in cleaning rules (TOML, embedded at compile time)
  src/error.rs           AppError -> {code, message}
  build.rs               Lists every IPC command (app manifest)
  capabilities/          Per-command permissions for the main window
```

## Added in later phases (not created yet)
`cleaners/` (the code that removes things, Phase 3), `services/` and `utils/`. The windows-rs wrappers live in `sys/` rather than `windows/`, because a module named `windows` would clash with the `windows` crate in `use` paths.

## Roadmap
Revised after the feature review (`docs/feature-matrix.md`). Each phase still needs its own go-ahead and must pass its acceptance criteria before the next starts.

| Phase | Release | Content |
| --- | --- | --- |
| 1 | 0.1.0 | Foundation: shell, navigation, themes, logging, errors (done) |
| 2 | 0.1.0 | System overview: CPU, memory, disk, Windows version (done) |
| 2.5 | 0.1.0 | Rules engine and safety layer: `rules/*.toml`, folder variables, scope guard, dry-run (done) |
| 3 | 0.1.0 | Clean UI: category tree, analyze, preview, confirm, Recycle Bin or permanent delete, history (done) |
| 4 | 0.2.0 | Privacy: browser cache, cookies and history per installed browser and profile (done; rules use a `{profile}` folder segment). |
| 5 | 0.2.0 | Startup apps: list and turn on/off (done). Scheduled tasks and context-menu entries still to do. |
| 3.5 | 0.2.0 | Processes and Services: list, end task, start/stop/restart, start type, priority, affinity, groups, disk use per process, restart as administrator (done). Network use per process is not feasible without system tracing. PC Manager-style items need the owner's approval |
| 4 | 0.2.0 | Privacy: browsers |
| 5 | 0.2.0 | Startup: startup apps, scheduled tasks, context menu, services, with backup and restore |
| 6 | 0.3.0 | Uninstall: list, run the program's own uninstaller, leftover review (done) |
| 7 | 0.3.0 | Storage (large files, folder sizes, duplicate finder), Monitor |
| 8 | 1.0.0 | Repair: SFC, DISM, Windows Update status, free-space wipe, TRIM |
| 8.5 | 1.0.0 | Registry with backups; saved-credential and event-log tools (typed confirmation) |
| 9 | 1.0.0 | Release engineering, security audit |
| 10 | after 1.0 | Update (winget), Drivers (driver updater), update channel, opt-in scheduling. Skipped by the owner: cloud drive cleaner, background-app optimizer. No Pro tier. |

Planned navigation groups from Phase 3: Clean up (Clean, Privacy, Registry), Manage (Startup, Uninstall, Storage), Maintain (Monitor, Repair, Update), then Settings. See `docs/design-brief.md`.

## Adding a command
1. Write `#[tauri::command]` fn in `commands/` returning `Result<T, AppError>`.
2. Register it in `generate_handler!` (`lib.rs`) and `COMMANDS` (`build.rs`).
3. Add `allow-<name>` to `capabilities/default.json`.
4. Wrap it in `src/scripts/ipc.js`.

