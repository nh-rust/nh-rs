<div align="center">

<img src="assets/logo.png" alt="nh-rs logo" width="160">

# nh-rs

**A fast desktop viewer for manga galleries through the nhentai API — Rust + GPUI**

![Rust](https://img.shields.io/badge/Rust-stable-orange?style=for-the-badge&logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GUI-GPUI-5B8DEF?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows%20%7C%20macOS-lightgrey?style=for-the-badge)
![API](https://img.shields.io/badge/API-nhentai%20v2-ED2553?style=for-the-badge)
![Version](https://img.shields.io/badge/Version-v1.9.0-green?style=for-the-badge)
![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)
![Audience](https://img.shields.io/badge/Service%20content-18%2B-critical?style=for-the-badge)

[Download](https://github.com/nh-rust/nh-rs/releases/latest) · [GitHub](https://github.com/nh-rust/nh-rs) · [Telegram](https://t.me/uly_lehanef)

[Русский README](README.md)

</div>

> This English translation is AI-assisted and may contain errors.

> ⚠️ Unofficial client: it is not affiliated with the service and does not ship its content. Downloads and cached images are stored on the user's device.
> The service content is intended for adults (18+).

## ✨ Features

- **macOS (beta):** universal build (arm64 + x86_64), macOS 12+; the API key is stored in Keychain; system HTTP/HTTPS proxy; the tray, login startup and portable updates are unavailable on macOS.
- **Catalog and search:** responsive grid and search by title, artists, groups, and tags.
- **Trending now:** a separate selection from the service, with refresh and catalog filters.
- **Filters:** language, page-count condition, excluded tags and sort order saved as a preset.
- **Gallery details:** large cover, clickable artists and tags, separate rows for groups, parodies and characters, local publication date and time (UTC if the time zone is unknown), page previews, and action buttons with a compact mode for narrow windows.
- **Reader:** vertical scrolling or single-page reading with highlighted page-turn areas and RTL support. The reader preloads nearby pages, cancels obsolete requests, limits its memory cache by size and caches original pages on disk.
- **Shelf library:** local bookmarks, reading history and resume from the last page.
- **Following:** follow artists and groups from their galleries and see a new-work counter.
- **Tags and following tables:** up to five columns; all tags on the current page are available by scrolling, while following shows up to 30 records per page. Tag sorting by name or popularity is saved separately for each tab.
- **Import and export:** bookmarks and followed artists/groups are stored as JSON and can be imported without duplicates.
- **Offline and export:** read downloaded works offline and save galleries as CBZ archives.
- **Appearance:** seven themes with color previews and an optional tint for reader pages.
- **Settings:** key management, reading preferences, offline storage usage, and separate cleanup options.
- **[System tray](docs/USER_GUIDE_EN.md#system-tray):** close to tray, start at sign-in, clear the cache, get update notifications, and manage local access in the `local-web` edition.
- **Proxy:** system (including GSettings on Linux), direct, HTTP, HTTPS, and SOCKS5 with remote DNS. Test and apply connection settings before entering a key.
- **Interface language:** Russian, English or automatic system-language selection; the built-in interface is 100% translated into English.
- **First launch:** logo, Russian/English switch and an offer to use a supported system language.
- **High refresh rates:** scrolling runs above 60 frames per second on high refresh rate displays.
- **Security:** the API key is stored in the system keyring; Linux also has an encrypted-file fallback. Logging out from settings checks that key removal succeeded.
- **Updates:** check GitHub Releases and install updates for AppImage, standalone release BIN/EXE and marked portable ZIP files. Updates keep the installed edition; use About to switch to `local-web`.
- **Navigation:** mouse side buttons move backward and forward, and the catalog has top and bottom pagination with direct page-number entry.
- **Scaling:** 100%, 125% or 150% for text, controls and the catalog grid.
- **Animations:** smooth screen transitions and sidebar collapsing can be disabled in Settings.
- **nhentai account:** synchronized account favorites, comment reading and a browser link for publishing comments, plus a separate Profile section. Local bookmarks remain separate.
- **Linux uninstall:** `bash packaging/uninstall-linux.sh` removes a selected installation and its application-menu and desktop shortcuts. DEB installations are handed to APT.
- **Local access** (optional `local-web` build): mobile catalog and reader, one-time QR pairing, a default network address shared by Settings and the tray, and shared bookmarks, history and appearance. [User guide](docs/USER_GUIDE_EN.md#local-access).

## 📦 Installation

1. Download a Linux, Windows or macOS package (macOS beta: the universal `.dmg` from CI artifacts) from the [releases page](https://github.com/nh-rust/nh-rs/releases/latest). For access from a phone, choose a file with `local-web` in its name.
2. Install or unpack it and start the application.
3. Enter an API key as described below.

To install the latest release interactively, run from the source directory:

- **Linux:** `bash packaging/install-linux.sh` — DEB, AppImage, ZIP or Flatpak.
- **Windows:** `.\packaging\windows\install.bat` — NSIS or MSI.

Both scripts ask which edition to install before asking for a format. Press Enter for `local-web` or choose `1` for the edition without it. To skip that question, pass `--minimum` / `--local-web` on Linux or `-Minimum` / `-LocalWeb` on Windows.

## 🚀 Project status

**Current source version 1.9.0** · The macOS beta (core scope) is prepared; builds and publication are pending. [Changelog](CHANGELOG_EN.md#190---2026-12-31) · [Plan](docs/PLAN_EN.md) · [macOS beta plan](docs/plan.md) · [1.8.1 review](docs/AUDIT-1.8.1.md#финальная-проверка-linux) (Russian)

See the [reading guide](docs/USER_GUIDE_EN.md#-reading) for image size limits.

- [What's new](CHANGELOG_EN.md)
- [Report a problem](https://github.com/nh-rust/nh-rs/issues)

## 📸 Screenshots

<details>
<summary>Show screenshots</summary>

|                                                                                                                                           |                                                                                                                                        |
|:-----------------------------------------------------------------------------------------------------------------------------------------:|:--------------------------------------------------------------------------------------------------------------------------------------:|
| **Catalog** <br><img src="docs/screenshots/nh-rs-catalog-black.png" alt="Desktop catalog" width="600">                                    | **Gallery details** <br><img src="docs/screenshots/nh-rs-manga-black.png" alt="Desktop gallery details" width="600">                   |
| **Reader** <br><img src="docs/screenshots/nh-rs-reader-black.png" alt="Desktop reader" width="600">                                       | **Settings** <br><img src="docs/screenshots/nh-rs-settings-black.png" alt="Desktop settings" width="600">                              |
| **Local access off** <br><img src="docs/screenshots/nh-rs-local-web-off.png" alt="Local access settings with the server off" width="600"> | **Local access on** <br><img src="docs/screenshots/nh-rs-local-web-on.png" alt="Local access settings with the server on" width="600"> |
| **The app is in the tray** <br><img src="docs/screenshots/nh-rs-tray.png" width="600">    | **Local access from the tray** <br><img src="docs/screenshots/nh-rs-tray-local-web.png" width="600">         |
| **Mobile web catalog** <br> <img src="docs/screenshots/nh-rs-web-catalog.png" alt="Mobile web catalog" width="200">                       | **Mobile web settings** <br> <img src="docs/screenshots/nh-rs-web-settings.png" alt="Mobile web settings" width="200">                 |
| **Mobile web gallery details** <br> <img src="docs/screenshots/nh-rs-web-manga.png" alt="Mobile web gallery details" width="200">         | **Mobile web reader** <br> <img src="docs/screenshots/nh-rs-web-reader.png" alt="Mobile web reader" width="200">                       |
| **Mobile web gallery tags** <br> <img src="docs/screenshots/nh-rs-web-tags.png" alt="Mobile web gallery tags" width="200">                | **Mobile web page previews** <br> <img src="docs/screenshots/nh-rs-web-preview.png" alt="Mobile web page previews" width="200">        |

</details>

## 🎨 Themes

<details>
<summary>Show screenshots</summary>

|                                                                                                      |                                                                                                            |
|:----------------------------------------------------------------------------------------------------:|:----------------------------------------------------------------------------------------------------------:|
| **Light** <br><img src="docs/screenshots/nh-rs-settings-white.png" alt="Light theme" width="600">    | **AMOLED** <br><img src="docs/screenshots/nh-rs-settings-amoled.png" alt="AMOLED theme" width="600">       |
| **Sepia** <br><img src="docs/screenshots/nh-rs-settings-sepia.png" alt="Sepia theme" width="600">    | **Midnight** <br><img src="docs/screenshots/nh-rs-settings-midnight.png" alt="Midnight theme" width="600"> |
| **Sakura** <br><img src="docs/screenshots/nh-rs-settings-sakura.png" alt="Sakura theme" width="600"> | **Matcha** <br><img src="docs/screenshots/nh-rs-settings-matcha.png" alt="Matcha theme" width="600">       |

</details>

## 🛠 Building from source

See [BUILD_EN.md](BUILD_EN.md) for dependencies, step-by-step build instructions and package formats for each operating system.

[Building for a specific CPU](BUILD_EN.md#building-for-a-specific-cpu) describes optional optimization for personal use.

The scripts save all selected artifacts in `dist/` with the version in their names:

- Linux: `bash packaging/build-linux.sh bin zip deb appimage flatpak`
- Windows: `.\packaging\windows\build.bat -Zip -Nsis -Msi` (the MSVC environment is loaded automatically)
- macOS: `bash packaging/build-macos.sh` — universal `.dmg` (only on macOS or in CI; see [BUILD_EN.md](BUILD_EN.md#macos))

Pass only the formats you need. With no arguments, the script builds the executable only. On Arch, `bash packaging/build-linux.sh deb` builds the DEB in a Debian 13 Docker container. When building an [AppImage](BUILD_EN.md#appimage), the script downloads missing `linuxdeploy` automatically.

<details>
<summary>Quick start</summary>

```bash
git clone https://github.com/nh-rust/nh-rs.git
cd nh-rs
cargo run
```

Use `cargo check` for a quick check without linking the application. Debug-build settings are described in the [development guide](docs/DEVELOPMENT_EN.md#build-and-run).

For development, `NH_RS_API_BASE_URL` sets the API endpoint. `NH_RS_MOCK_API=1` replaces API calls with test data. For offline testing, point both `NH_RS_IMAGE_HOSTS` and `NH_RS_PREVIEW_HOSTS` at a local image server and [isolate the test profile](docs/DEVELOPMENT_EN.md#tests).

System dependencies and detailed checks are listed in [docs/DEVELOPMENT_EN.md](docs/DEVELOPMENT_EN.md).

</details>

## 🔑 First launch and API key

Obtain an API key from nhentai and enter it on the first launch. The application validates it with `GET /user` and stores it in protected storage. See [docs/SECURITY_EN.md](docs/SECURITY_EN.md) for details.

## 🔐 Security

The API key is never written in plaintext: Windows uses Credential Manager, Linux uses Secret Service, macOS uses Keychain, and Linux has an optional passphrase-encrypted age file. When system storage is unavailable, you can keep the key in memory for the current session. The key is not logged or written to settings or caches. See [docs/SECURITY_EN.md](docs/SECURITY_EN.md).

## 📚 Documentation

- [Architecture](docs/ARCHITECTURE_EN.md) — modules and data flow
- [API](docs/API_EN.md) — endpoints and models
- [Security](docs/SECURITY_EN.md) — key storage and threat model
- [User guide](docs/USER_GUIDE_EN.md) — user instructions
- [Build guide](BUILD_EN.md) — manual builds and package formats
- [Development](docs/DEVELOPMENT_EN.md) — development environment and tests
- [1.8.1 security, dependency and performance review](docs/AUDIT-1.8.1.md) (Russian)
- [Color palettes](docs/THEMES_EN.md) — theme colors and their use
- [Test machines](docs/TEST_MACHINE_EN.md) — environments and historical results
- [1.2.0 build benchmark](docs/BUILD_BENCHMARK_EN.md) — clean build measurements
- [Changelog](CHANGELOG_EN.md) — release history
- [Contributing](CONTRIBUTING_EN.md) — development, translations and issue reports
- [Development plan](docs/PLAN_EN.md) · [development log](docs/PROGRESS_EN.md)

The English UI and documentation were prepared with AI assistance and may contain errors. Please report corrections through an issue or pull request.

## 📄 License

The project is distributed under the MIT license; see [LICENSE](LICENSE).

## 🙏 Thanks

- [GPUI](https://www.gpui.rs/) — UI framework
- [gpui-component](https://github.com/longbridge/gpui-component) — component library
