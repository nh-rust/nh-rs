# Development

> English translation of [DEVELOPMENT.md](DEVELOPMENT.md). This document is AI-assisted and may contain errors.

## System dependencies

Linux needs Wayland/X11, xkbcommon, fontconfig, Vulkan, D-Bus and FreeType development packages. HTTP uses rustls, so OpenSSL headers are not required. Windows needs Visual Studio Build Tools, the C++ workload, the Windows SDK and the `x86_64-pc-windows-msvc` toolchain.

## Build and run

```bash
cargo build
cargo run
cargo build --release
```

Use `NH_RS_MOCK_API=1 cargo run` for a network-free UI run. Other development variables are `NH_RS_API_BASE_URL` and `NH_RS_IMAGE_HOSTS`.

The project pins `gpui = 0.3.0`, `gpui_platform = 0.3.0`, `gpui-component = 1.0.0` and `gpui-kit-assets = 1.0.0`. GPUI crates must be upgraded as a compatible set. After dependency changes, run `cargo tree -d`; duplicate GPUI versions are not expected.

## Checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo tree -d
```

Tests cover the API client with wiremock, model deserialization, key storage, image caching, CBZ export, settings, reader behavior and headless GPUI views. Real API keys are never used.

## Adding features

For a new API operation, add the model, trait method, real client implementation, mock implementation, wiremock tests and both API documents. For a new screen, create an entity under `src/ui/`, keep state changes on the GPUI executor, run blocking work in the background executor and update `docs/ARCHITECTURE.md` plus `docs/ARCHITECTURE_EN.md`.

Add static UI translations to `src/ui/i18n.rs`. For dynamic messages, use `tr_format!` with full Russian and English format strings and shared arguments. Render errors and status messages in the active language so existing messages also update when the language changes. Check Russian, English and System modes. The system locale is read with `sys-locale`.

## Release

The current source version is 1.5.0. See [BUILD_EN.md](../BUILD_EN.md) for packaging commands, expected artifact names, and publishing instructions.
