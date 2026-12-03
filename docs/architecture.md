# fluxCare architecture

```
src/                     Frontend: HTML, CSS, vanilla JS ES modules (shipped as-is, no bundler)
  scripts/routes.js      Navigation table and hash parsing (pure, tested)
  scripts/theme.js       System/light/dark preference (pure core, tested)
  scripts/ipc.js         The only bridge to Rust; normalizes errors
  scripts/components.js  DOM builders (button, card, badge, dialog, toast, empty state)
  scripts/views/         One file per page
src-tauri/               Backend: Rust + Tauri 2
  src/commands/          Thin Tauri commands (validate input, call services)
  src/models/            Serializable data types
  src/error.rs           AppError -> {code, message}
  build.rs               Lists every IPC command (app manifest)
  capabilities/          Per-command permissions for the main window
```

## Added in later phases (not created yet)
`src-tauri/src/safety/` (approved roots, protected paths, path validation), `cleaners/`, `windows/` (windows-rs wrappers), `services/`, `utils/`, and `rules/` (transparent cleaning rules).

## Roadmap
| Phase | Release | Content |
| --- | --- | --- |
| 1 | 0.1.0 | Foundation: shell, navigation, themes, logging, errors (done) |
| 2 | 0.1.0 | System overview: CPU, memory, disk, Windows version |
| 3 | 0.1.0 | CareClean: scan, preview, confirm, Recycle Bin, history |
| 4-5 | 0.2.0 | CarePrivacy, CareStartup |
| 6-7 | 0.3.0 | CareUninstall, CareStorage, CareMonitor |
| 8-9 | 1.0.0 | CareRepair, release engineering, security audit |

## Adding a command
1. Write `#[tauri::command]` fn in `commands/` returning `Result<T, AppError>`.
2. Register it in `generate_handler!` (`lib.rs`) and `COMMANDS` (`build.rs`).
3. Add `allow-<name>` to `capabilities/default.json`.
4. Wrap it in `src/scripts/ipc.js`.
