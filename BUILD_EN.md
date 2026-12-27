# Building nh-rs 1.5.0

[Подробная инструкция на русском](BUILD.md)

This document describes x86-64 Linux and Windows builds. Build Linux artifacts on Linux and Windows artifacts on Windows 10/11.

| Platform | Package | Expected file in `dist/` |
| --- | --- | --- |
| Linux | Executable | `nh-rs-1.5.0-linux-x86_64.bin` |
| Linux | Portable ZIP | `nh-rs-1.5.0-linux-x86_64.zip` |
| Linux | DEB | `nh-rs_1.5.0-1_amd64.deb` |
| Linux | AppImage | `nh-rs-1.5.0-x86_64.AppImage` |
| Linux | Flatpak | `nh-rs-1.5.0-x86_64.flatpak` |
| Windows | Executable | `nh-rs-1.5.0-windows-x64.exe` |
| Windows | Portable ZIP | `nh-rs-1.5.0-windows-x64.zip` |
| Windows | NSIS installer | `nh-rs-1.5.0-setup-x64.exe` |
| Windows | MSI installer | `nh-rs-1.5.0-x64.msi` |

## Linux

Install the GPUI system packages listed in [docs/DEVELOPMENT_EN.md](docs/DEVELOPMENT_EN.md), then run:

```bash
bash packaging/build-linux.sh bin zip deb appimage flatpak
```

Pass only the formats you need. On Arch, DEB builds use Docker with Debian 13. AppImage builds download `linuxdeploy` into `target/appimage-tools/` when needed. See the [package prerequisites](BUILD.md#linux) before building.

## Windows

Use the MSVC toolchain and Visual Studio Build Tools with the C++ workload and Windows SDK. For installers, also install [NSIS 3](BUILD.md#nsis) or [.NET and WiX Toolset CLI 5.0.2](BUILD.md#msi), as applicable. Run from the repository root:

```powershell
.\packaging\windows\build.bat -Zip -Nsis -Msi
```

The wrapper loads the x64 MSVC environment and calls the PowerShell builder. Omit the flags if you only need the executable. The builder reads the package version from `Cargo.toml`.

## Publishing on GitHub

1. Build all release artifacts from the same source revision. Each portable ZIP should contain `nh-rs-portable.txt` alongside the executable.
2. Use the `v1.5.0` tag for that revision and the `1.5.0` notes from the [English](CHANGELOG_EN.md#150---2026-12-27) or [Russian changelog](CHANGELOG.md#150---2026-12-27) for the release description. Upload the files from `dist/` as individual assets with the names in the table. The app updater relies on the exact names of both ZIP files and the AppImage, plus their `size` and `digest` (`sha256:…`) fields from the GitHub Releases API.
3. Publish as a stable release. Confirm that the [latest release page](https://github.com/nh-rust/nh-rs/releases/latest) points to the new version and the Linux installer offers the expected downloads.

Do not publish `target/`, secrets, `*.age` files or screenshots containing real service content.
