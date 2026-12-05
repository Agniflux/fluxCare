# fluxCare - project rules for Claude Code

Read this whole file before doing any work.

**Product:** fluxCare. Always write it exactly like that: `flux` lowercase, `C` uppercase.
**Tagline:** Your PC. In Good Health.
**Platform:** Windows 10/11 x64. **License:** MIT.

## Stack (mandatory)
- Backend: Rust stable, Tauri 2, `windows-rs` for Windows APIs (from Phase 2).
- Frontend: HTML5, CSS3, vanilla JavaScript (ES modules). Lucide icons and Inter are vendored locally.
- Forbidden: React, TypeScript, Vue, Angular, Next.js, Svelte, SolidJS, egui, eframe. No frontend framework without explicit owner approval.
- Node is for dev tooling only (ESLint, Tauri CLI, asset vendoring). No bundler.

## Architecture rules
- All filesystem and Windows operations are implemented in Rust. JavaScript never touches the filesystem.
- JS calls Rust only through narrowly scoped Tauri commands wrapped by `src/scripts/ipc.js`.
- Every new command must be added in three places: `#[tauri::command]` + `generate_handler!` in `src-tauri/src/lib.rs`, the `COMMANDS` list in `src-tauri/build.rs`, and an `allow-<command>` entry in `src-tauri/capabilities/default.json`.
- Never expose arbitrary shell or path execution to JavaScript.
- Build DOM with `textContent` / `components.js`. No `innerHTML` (enforced by `npm run build`).

## Safety rules for any feature that deletes or changes things
1. Never delete without explicit user confirmation. Scan first, show exact files and categories.
2. Approved cleaning roots and protected-path exclusions; canonicalize paths, reject traversal, guard against symlink/junction escapes, revalidate right before acting.
3. Prefer the Recycle Bin. Handle locked files safely. Never terminate applications automatically. Do not elevate unnecessarily.
4. Keep local operation logs.
5. **Registry (owner-approved change, replaces "no registry cleaner"):** a registry cleaner is allowed only as the user-started CareRegistry module (Phase 8.5). It must scan first, preview every key, export a `.reg` backup before any change, keep a restore list, block protected keys, never run automatically or on a schedule, and never claim a speed-up. Registry reads for startup and installed-app discovery stay allowed. Free-space wipe, SSD TRIM, saved credentials and network passwords, and event-log clearing are also allowed under the same rules plus typed confirmation. See `docs/feature-matrix.md` section 4.
6. No telemetry, ads, analytics or unnecessary network connections.
7. CCleaner and the old `New folder` prototype are feature references only. Do not copy their rule files, strings, palette, icons, illustrations, layout or decompiled data. Write fluxCare's own rules, copy and design.

## Design
Colours and spacing come from the fluxCare design system (tokens in `src/styles/main.css`). Light and dark themes. Never show mock system information as real measurements.

## Workflow
- One focused feature at a time. Never implement the whole app at once. Do not start a phase before the previous one passes acceptance.
- For each task: implement, add tests, format, lint, test, review security, summarize, list known limitations.
- Tests use temporary directories. Never run destructive tests against real user folders.
- Never push or publish without explicit authorization.

## Checks (all must pass before a task is complete)
```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run test
npm run build
```

## Roadmap status
Phases 1 (Foundation) and 2 (System Overview) done. Next: Phase 2.5 (rules engine and safety layer). See `docs/architecture.md`, `docs/feature-matrix.md` and `docs/design-brief.md`.
