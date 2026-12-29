# Test machine

[Russian version](TEST_MACHINE.md)

> English translation of [TEST_MACHINE.md](TEST_MACHINE.md). This document is AI-assisted and may contain errors.

This document records the test environments and historical results from
December 26–27, 2026. The development log records later results for
[1.7.0](PROGRESS_EN.md#version-170--local-web-access-2026-12-28) and
[1.8.0](PROGRESS_EN.md#version-180--gallery-links-and-system-tray-2026-12-29).
See the [1.8.1 audit](AUDIT-1.8.1.md#финальная-проверка-linux) for current test environments and build results (Russian).

## Summary

| Property         | Value                                     |
| ---------------- | ----------------------------------------- |
| OS               | Arch Linux rolling                        |
| Architecture     | x86_64                                    |
| Kernel           | `7.4.0-2-cachyos-eac`, `PREEMPT_DYNAMIC`  |
| CPU              | AMD Ryzen 7 5700X, 8 cores / 16 threads   |
| RAM              | 62 GiB                                    |
| GPU              | NVIDIA GeForce RTX 5060, 8 GiB            |
| GPU driver       | NVIDIA 620.85.02                          |
| Graphics session | Wayland                                   |
| Compositor       | Mango WM 0.19.19                          |
| Current display  | 2560×1440, 164.998 Hz, Wayland scale 1.25 |
| Project          | `nh-rs` 1.2.0 (initial baseline)          |
| Project branch   | `dev`                                     |

## Operating system and graphics

The machine runs Arch Linux rolling with an active Wayland session:

```text
XDG_SESSION_TYPE=wayland
XDG_CURRENT_DESKTOP=mango
WAYLAND_DISPLAY=wayland-0
DISPLAY=:0
```

`DISPLAY=:0` indicates an available XWayland display; the primary session type is Wayland. Output uses the NVIDIA DRM module (`nvidia_drm`), and Vulkan sees the discrete NVIDIA GPU:

```text
Vulkan Instance Version: 1.4.370
GPU: NVIDIA GeForce RTX 5060
Vulkan driver: NVIDIA 620.85.02
VK_KHR_wayland_surface: available
VK_KHR_xcb_surface: available
VK_KHR_xlib_surface: available
```

The connected display is a DNS KQ27N1, currently running at 2560×1440 and 164.998 Hz. The compositor scale is 1.25. Record this separately from the built-in nh-rs scale setting (100%, 125%, 150%) when visually checking GPUI.

## Development tools

| Tool                           | Version / state                          |
| ------------------------------ | ---------------------------------------- |
| `rustc`                        | 1.100.0, host `x86_64-unknown-linux-gnu` |
| `cargo`                        | 1.100.0                                  |
| `rustup`                       | active `stable-x86_64-unknown-linux-gnu` |
| Additional installed toolchain | `1.100.1-x86_64-unknown-linux-gnu`       |
| GCC                            | 16.2.1                                   |
| Clang                          | 23.1.7                                   |
| CMake                          | 4.5.2                                    |
| GNU Make                       | 4.4.1                                    |
| pkg-config                     | 3.0.11                                   |
| Python                         | 3.14.10                                  |
| Git                            | 2.98.0                                   |
| Docker                         | 29.10.2                                  |

The project pins these primary GPUI versions:

| Component         | Version  |
| ----------------- | -------- |
| `gpui`            | `=0.3.0` |
| `gpui_platform`   | `=0.3.0` |
| `gpui-component`  | `=1.0.0` |
| `gpui-kit-assets` | `=1.0.0` |

## GPUI system dependencies

Versions checked with `pkg-config`:

| Library        | Version |
| -------------- | ------- |
| fontconfig     | 2.18.4  |
| wayland-client | 1.26.0  |
| libxkbcommon   | 1.13.3  |
| xcb            | 1.17.0  |
| Vulkan loader  | 1.4.370 |
| freetype2      | 2.15.0  |
| Mesa           | 26.3.3  |
| Wayland        | 1.26.0  |
| Xorg common    | 26.1.0  |
| D-Bus          | 1.16.6  |
| GNOME Keyring  | 51.1    |

Installed Linux packaging tools:

- `desktop-file-validate` 0.29;
- Flatpak 1.18.6;
- `flatpak-builder` 1.4.12;
- Docker 29.10.2.

## Project state when data was collected

- Branch: `dev`.
- Package version in `Cargo.toml` for the initial baseline: `1.2.0`.
- GPUI builds with one `gpui` version (0.3.0) and one `gpui-component` version (1.0.0).

## Checks performed on this machine

From the repository root:

```bash
cargo fmt --all -- --check
cargo check
cargo test
```

Initial environment-check result:

```text
cargo fmt: pass
cargo check: pass
cargo test: 144 passed; 0 failed
```

For preparation of the 1.3.0 sources, `cargo fmt --all -- --check`, `cargo check`, `cargo test` (154 tests), `cargo clippy --all-targets -- -D warnings`, `cargo build` and `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` also passed.

In a separate Mango WM Wayland session using `MockMangaApi`, the 100/125/150% scale controls, catalog grid relayout and scale persistence after theme changes were checked. The nested session’s system scale was 100%. A restart with 150% saved was checked by the input-field width on the first-launch screen.

Linux metadata checks:

```bash
python3 -m json.tool packaging/nh-rs.flatpak.json
desktop-file-validate assets/io.github.skadi_project.nh_rs.desktop
```

The full check set also includes:

```bash
cargo clippy --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo tree -d
```

# Windows test machine

## Summary

| Property       | Value                                                                                      |
| -------------- | ------------------------------------------------------------------------------------------ |
| OS and edition | Windows 10 Pro                                                                             |
| OS version     | 26H2, build `26300.9974`                                                                   |
| Architecture   | x86_64                                                                                     |
| CPU            | AMD Ryzen 7 5700X, 8 cores / 16 threads                                                    |
| RAM            | 63.9 GiB (about 64 GiB)                                                                    |
| GPU            | NVIDIA GeForce RTX 5060                                                                    |
| GPU driver     | `32.0.16.1692`                                                                             |
| Display        | 2560×1440, 164 Hz, Windows scale 125%                                                      |
| Rendering      | GPUI Windows backend; dependency graph builds `gpui_renderer_d3d11` (runtime not profiled) |
| Project        | `nh-rs` 1.2.0                                                                              |
| Branch         | `dev`                                                                                      |
| Commit         | `45c180a`                                                                                  |

## Development tools

| Tool             | Version / state                                                                                                                   |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `rustc`          | 1.101.0, host `x86_64-pc-windows-msvc`                                                                                            |
| `cargo`          | 1.101.0                                                                                                                           |
| `rustup`         | `stable-x86_64-pc-windows-msvc` (directory override)                                                                              |
| MSVC Build Tools | Visual Studio Community 2026 `18.13.2` installed; Build Tools 2026 detected                                                       |
| Windows SDK      | `10.0.26100.0`                                                                                                                    |
| `link.exe`       | available after `VsDevCmd.bat` initializes the environment in `packaging/windows/build.bat`; unavailable from ordinary PowerShell |
| `rc.exe`         | SDK `10.0.26100.0`; path is added by the Visual Studio environment                                                                |
| WiX CLI          | found, version 5.0.2                                                                                                              |
| NSIS             | not found in the current `PATH`                                                                                                   |
| Git              | `2.56.1.windows.1`                                                                                                                |
| CMake            | not found in the current `PATH`                                                                                                   |
| PowerShell       | `5.1.26100.9818`                                                                                                                  |

## Graphics and system components

Collected with PowerShell and diagnostic tools:

```powershell
Get-ComputerInfo | Select-Object WindowsProductName, WindowsDisplayVersion, OsBuildNumber, CsSystemType
Get-CimInstance Win32_Processor | Select-Object Name, NumberOfCores, NumberOfLogicalProcessors
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion, AdapterRAM
Get-CimInstance Win32_DesktopMonitor | Select-Object Name, ScreenWidth, ScreenHeight
rustc -Vv
cargo -V
```

| Component                | Value                                                                           |
| ------------------------ | ------------------------------------------------------------------------------- |
| Windows display scale    | 125% (`AppliedDPI=120`)                                                         |
| GPU API / driver         | NVIDIA D3D11-capable backend; driver `32.0.16.1692`                             |
| Visual C++ runtime       | not checked separately                                                          |
| Desktop                  | Windows desktop                                                                 |
| Multiple-display scaling | one active 2560×1440 display; DPI transitions between displays were not checked |

## Build and checks

| Check                                                         | Result                                           | Date       |
| ------------------------------------------------------------- | ------------------------------------------------ | ---------- |
| `cargo fmt --all -- --check`                                  | pass                                             | 2026-12-26 |
| `cargo check`                                                 | pass                                             | 2026-12-26 |
| `cargo clippy --all-targets -- -D warnings`                   | pass                                             | 2026-12-26 |
| `cargo test`                                                  | 136 passed; 0 failed                             | 2026-12-26 |
| `cargo build --release` through `packaging/windows/build.bat` | pass; created `dist/nh-rs-1.2.0-windows-x64.exe` | 2026-12-26 |
| Debug build launch                                            | pass                                             | 2026-12-26 |
| Release build launch                                          | pass                                             | 2026-12-26 |
| Embedded EXE icon                                             | pass                                             | 2026-12-26 |
| Windows Credential Manager                                    | pass                                             | 2026-12-26 |
| Portable ZIP                                                  | pass                                             | 2026-12-26 |
| NSIS installer                                                | not checked                                      | —          |
| MSI installer                                                 | pass                                             | 2026-12-26 |
| `cargo tree -d`                                               | no duplicate GPUI versions                       | 2026-12-26 |

The application was launched from PowerShell and from the built EXE. The window appeared without a console and with the application icon. MSI installed for all users under `Program Files`, created a Start-menu shortcut, was replaced by the next test package and was removed successfully. NSIS was not checked.

## Visual scenarios

- [x] The window opens without a console.
- [x] 100%, 125% and 150% scales immediately change text, buttons, fields and the catalog grid.
- [x] The selected scale persists after theme changes and restart.
- [x] Mouse-wheel scrolling works in Catalog, Details, Settings, Tags, the library and Reader.
- [x] Mouse side buttons move backward and forward through screen history.
- [x] The icon appears in the EXE, shortcut, taskbar and installed packages.
- [x] The window title shows the current section and current Reader page.
- [x] Offline download and CBZ export show the correct state.
