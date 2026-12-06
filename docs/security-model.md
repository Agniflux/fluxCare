# fluxCare security model

The first-release review is in `docs/security-audit.md`.

- **Process model:** Rust owns all system access. The web view only renders UI.
- **IPC:** only commands listed in `build.rs` exist as permissions; `capabilities/default.json` grants the main window exactly those plus `core:default`. No fs, shell, opener or http plugins are installed.
- **CSP:** `default-src 'self'`, no remote origins, no `unsafe-eval`, no inline script. Set in `tauri.conf.json` and mirrored in `index.html`.
- **No raw HTML:** UI text is set with `textContent`; `npm run build` rejects `innerHTML`, remote URLs and framework imports.
- **Logging:** local rotating file in the app log directory. Frontend error reports are length-limited and stripped of control characters.
- **Network:** none. No telemetry, no update check.
- **Privileges:** runs as the current user. Some Repair, Registry and Services actions need administrator rights; fluxCare never elevates by itself, it offers a "restart as administrator" button and Windows asks first.

Deletion safety rules (approved roots, protected paths, canonicalization, junction handling, revalidation, Recycle Bin) are specified in `CLAUDE.md` and will be implemented and tested in Phase 3.
