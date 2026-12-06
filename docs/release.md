# Releasing fluxCare

Releases are cut by a maintainer. Nothing is published automatically.

## Before tagging
1. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run lint`, `npm run test`, `npm run build` all pass.
2. `cargo audit` (install with `cargo install cargo-audit`) and `npm audit --omit=dev` report nothing unfixed.
3. Set the version in `Cargo.toml` (`[workspace.package]`), `package.json` and `src-tauri/tauri.conf.json` to the same number, and add its notes to `docs/release-notes.md`.
4. Build locally: `npx tauri build`. Install the NSIS installer in a clean Windows 10 or 11 VM, run through each page, uninstall, and confirm nothing is left but the user's logs.
5. Replace the security contact placeholder in `SECURITY.md`.

## Tagging
`git tag vX.Y.Z` then push the tag. `.github/workflows/release.yml` builds the NSIS and MSI installers, writes `SHA256SUMS.txt`, and creates a **draft** release. A maintainer reviews the draft and publishes it.

## Verifying a download
Compare the file's SHA-256 (`Get-FileHash <file>`) with `SHA256SUMS.txt` on the release page.

## Not yet in place
Code signing (a certificate is needed; unsigned builds trigger SmartScreen) and an update channel (Phase 10).
