<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src/assets/brand/fluxcare-horizontal-white.svg">
    <img src="src/assets/brand/fluxcare-horizontal.svg" alt="fluxCare" width="320">
  </picture>
</p>

# fluxCare

**Your PC. In Good Health.**

fluxCare is a free, open-source Windows maintenance app built with Rust, Tauri 2 and plain HTML, CSS and JavaScript. It is in early development. So far it has an Overview of this PC, Clean (temporary files and caches), Privacy (browser cache, cookies and history), Startup (programs that start with Windows), and Processes and Services. Everything is previewed first and nothing is removed without your confirmation.

## Principles
- Open source, free, no advertisements, no bundled software.
- No telemetry, analytics or unnecessary network connections.
- Nothing is deleted without a preview and your explicit confirmation.
- Transparent cleaning rules and local operation logs.

## Planned modules
Overview, Clean, Privacy, Registry, Startup, Uninstall, Storage, Monitor, Repair, Update. See the roadmap in `docs/architecture.md`, the feature list in `docs/feature-matrix.md` and the design brief in `docs/design-brief.md`.

## Requirements (to build)
- Windows 10/11 x64 with WebView2
- Rust stable (MSVC toolchain) and Visual Studio C++ Build Tools
- Node.js 20+ (dev tooling only)
- Tauri CLI: `cargo install tauri-cli --version "^2"`

## Develop
```powershell
npm install
npm run vendor      # copies Lucide icons from node_modules into src/assets
npm run css         # builds src/styles/app.css with Tailwind (cargo tauri dev also runs it)
cargo tauri dev
```

## Check
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run test
npm run build
```

## Build
```powershell
cargo tauri build --debug --no-bundle
```
Installers: `npx tauri build` makes NSIS and MSI packages in `target/release/bundle`. See `docs/release.md`.

## License
MIT. Bundled Katagami (SIL OFL) and Lucide (ISC) license texts are in `src/assets/`. Tailwind CSS and Flowbite are MIT.
