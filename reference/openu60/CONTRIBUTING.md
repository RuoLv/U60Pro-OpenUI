# Contributing

Thanks for your interest in contributing!

## Prerequisites

- **Rust toolchain** (stable) — install via [rustup](https://rustup.rs/)
- **Cross-compilation target**: `aarch64-unknown-linux-musl` (or `cargo zigbuild`)
- **ADB** for deploying to the device
- **A ZTE U60 Pro** (MU5250) with ADB access enabled
- **pnpm + Node 22** to build the web panel

## Architecture

| Component | Path | Description |
|---|---|---|
| zte-agent | `zte-agent/` | Rust HTTP agent on the device, API on port 9090 |
| Touchscreen UI | `screen/` | `openu60-screen` (DRM/KMS, 320×480) |
| Web panel | `web-admin/` | React + Vite, embedded into the agent binary |
| Installers | `desktop/` | macOS SwiftUI app and cross-platform Rust installer |

See [docs/openu60/architecture.md](docs/openu60/architecture.md).

## Development Setup

```bash
# Web panel (optional; the agent embeds a placeholder if it is not built)
cd web-admin && pnpm install && pnpm build

# Agent and touchscreen
rustup target add aarch64-unknown-linux-musl
cargo build --release --target aarch64-unknown-linux-musl -p zte-agent -p openu60-screen

# Or use the project script
scripts/u60/06_build_agent.sh
```

Deploy via ADB:

```bash
scripts/u60/04_deploy_agent.sh target/aarch64-unknown-linux-musl/release/zte-agent
```

## Tests

```bash
cargo test -p zte-agent -p openu60-screen
```

The touchscreen pages can be rendered off-device:

```bash
cargo run -p openu60-screen --bin screen-preview -- <sans.ttf> <digits.ttf> out/
```

## Code Style

- Run `cargo fmt` before committing.
- Run `cargo clippy` and fix warnings.
- Keep the API in `zte-agent/src/server.rs` and the UI in `screen/src/pages/` — one file per page.
- Do not disable daemons listed in `/etc/config/zte_topsw_daemon.conf` via init.d; see [CLAUDE.md](CLAUDE.md).

## Submitting Issues

- Use the provided issue templates.
- Include the device firmware version and the agent version.
- Attach relevant logs (`/tmp/zte-agent.log`).

## Submitting Pull Requests

1. Fork the repository and create a feature branch from `main`.
2. Make focused commits.
3. Ensure `cargo fmt`, `cargo clippy` and `cargo test` pass.
4. Test on a real device if possible.
5. Describe what changed and how you tested it.

## Code of Conduct

This project follows the [Contributor Covenant Code of Conduct](CODE_OF_CONDUCT.md). Please read it before participating.