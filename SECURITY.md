# Security policy

fluxCare will delete files and read system settings, so we treat security reports seriously.

## Reporting
Do not open a public issue for a vulnerability. Contact the maintainers privately (a contact address will be added before the first public release). Include steps to reproduce and the affected version.

## Scope examples
Path traversal or symlink/junction escapes in cleaning, deleting outside approved roots, IPC commands reachable beyond their capability, injection into the web view, and any unexpected network traffic.

## Design summary
See `docs/security-model.md`.
