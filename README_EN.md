<div align="center">

<img src="assets/logo.png" alt="nh-rs logo" width="160">

# nh-rs

**A fast desktop viewer for manga galleries through the nhentai API — Rust + GPUI**

![Rust](https://img.shields.io/badge/Rust-stable-orange?style=for-the-badge&logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GUI-GPUI-5B8DEF?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-lightgrey?style=for-the-badge)
![API](https://img.shields.io/badge/API-nhentai%20v2-ED2553?style=for-the-badge)
![Version](https://img.shields.io/badge/Version-v1.6.0-success?style=for-the-badge)
![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)
![Audience](https://img.shields.io/badge/Service%20content-18%2B-critical?style=for-the-badge)

[Download](https://github.com/nh-rust/nh-rs/releases/latest) · [GitHub](https://github.com/nh-rust/nh-rs) · [Telegram](https://t.me/uly_lehanef)

[Русский README](README.md)

</div>

> This English translation is AI-assisted and may contain errors.

> ⚠️ Unofficial client: it is not affiliated with the service, and it does not store or distribute content.
> The service content is intended for adults (18+).

## ✨ Features

- **Catalog and search:** responsive grid and search by title, artists, groups, and tags.
- **Trending now:** a separate selection from the service, with refresh and catalog filters.
- **Filters:** language, page-count condition, excluded tags and sort order saved as a preset.
- **Gallery details:** large cover, clickable artists and tags, separate rows for groups, parodies and characters, publication date and time in the local time zone, configurable page previews and quick preview enlargement.
- **Reader:** vertical scrolling or single-page reading with highlighted page-turn areas and RTL support, plus page preloading and caching.
- **Shelf library:** local bookmarks, reading history and resume from the last page.
- **Following:** follow artists and groups from their galleries and see a new-work counter.
- **Tags and following tables:** up to five columns; all tags on the current page are available by scrolling, while following shows up to 30 records per page. Tag sorting by name or popularity is saved separately for each tab.
- **Import and export:** bookmarks and followed artists/groups are stored as JSON and can be imported without duplicates.
- **Offline and export:** read downloaded works offline and save galleries as CBZ archives.
- **Appearance:** seven themes with color previews and an optional tint for reader pages.
- **Settings:** six sections, including key management, reading preferences, offline storage usage, and separate cleanup options.
- **Proxy:** system (including GSettings on Linux), direct, HTTP, HTTPS, and SOCKS5 with remote DNS. Test and apply connection settings before entering a key.
- **Interface language:** Russian, English or automatic system-language selection; the built-in interface is 100% translated into English.
- **Security:** the API key is stored in the system keyring; Linux also has the encrypted-file fallback described in the security guide.
- **Updates:** check GitHub Releases, read the built-in changelog and install verified updates for AppImage and marked portable ZIP files.
- **Navigation:** mouse side buttons move backward and forward, and the catalog has top and bottom pagination with direct page-number entry.
- **Scaling:** 100%, 125% or 150% for text, controls and the catalog grid.
- **Animations:** smooth screen transitions and sidebar collapsing can be disabled in Settings.
- **nhentai account:** synchronized account favorites, comment reading and a browser link for publishing comments, plus a separate Profile section. Local bookmarks remain separate.
- **Linux uninstall:** `bash packaging/uninstall-linux.sh` removes a selected installation and its application-menu and desktop shortcuts. DEB installations are handed to APT.

## 📦 Installation

1. Download a Linux or Windows package from the [releases page](https://github.com/nh-rust/nh-rs/releases/latest).
2. Install or unpack it and start the application.
3. Enter an API key as described below.

To interactively install the latest Linux release (DEB, AppImage, ZIP or Flatpak), run `bash packaging/install-linux.sh` from the source directory. After installation, nh-rs appears in the application menu.

## 🚀 Project status

The source version is **1.6.0**. See the [changelog](CHANGELOG_EN.md#160---2026-12-28) for changes and the [releases page](https://github.com/nh-rust/nh-rs/releases) for published packages.

- [What's new](CHANGELOG_EN.md)
- [Report a problem](https://github.com/nh-rust/nh-rs/issues)

## 📸 Screenshots

<details>
<summary>Show screenshots</summary>

### Dark theme

**Catalog**

![nh-rs catalog](docs/screenshots/nh-rs-catalog-black.png)

**Gallery details**

![nh-rs gallery](docs/screenshots/nh-rs-manga-black.png)

**Reader**

![nh-rs reader](docs/screenshots/nh-rs-reader-black.png)

**Tags**

![nh-rs tags](docs/screenshots/nh-rs-tags-black.png)

**Settings**

![nh-rs settings](docs/screenshots/nh-rs-settings-black.png)

### Light theme

**Catalog**

![nh-rs catalog](docs/screenshots/nh-rs-catalog-white.png)

**Gallery details**

![nh-rs gallery](docs/screenshots/nh-rs-manga-white.png)

**Reader**

![nh-rs reader](docs/screenshots/nh-rs-reader-white.png)

**Tags**

![nh-rs tags](docs/screenshots/nh-rs-tags-white.png)

**Settings**

![nh-rs settings](docs/screenshots/nh-rs-settings-white.png)

</details>

## 🎨 Themes

<details>
<summary>Show screenshots</summary>

**AMOLED**

![AMOLED](docs/screenshots/nh-rs-settings-amoled.png)

**Sepia**

![Sepia](docs/screenshots/nh-rs-settings-sepia.png)

**Midnight**

![Midnight](docs/screenshots/nh-rs-settings-midnight.png)

**Sakura**

![Sakura](docs/screenshots/nh-rs-settings-sakura.png)

**Matcha**

![Matcha](docs/screenshots/nh-rs-settings-matcha.png)

</details>

## 🛠 Building from source

See [BUILD_EN.md](BUILD_EN.md) for dependencies, step-by-step build instructions and package formats for each operating system.

The scripts save all selected artifacts in `dist/` with the version in their names:

- Linux: `bash packaging/build-linux.sh bin zip deb appimage flatpak`
- Windows: `.\packaging\windows\build.bat -Zip -Nsis -Msi` (the MSVC environment is loaded automatically)

Pass only the formats you need. With no arguments, the script builds the executable only. On Arch, `bash packaging/build-linux.sh deb` builds the DEB in a Debian 13 Docker container. When building an [AppImage](BUILD_EN.md#appimage), the script downloads missing `linuxdeploy` automatically.

<details>
<summary>Quick start</summary>

```bash
git clone https://github.com/nh-rust/nh-rs.git
cd nh-rs
cargo run
```

Use `cargo check` for a quick check without linking the application. Debug-build settings are described in the [development guide](docs/DEVELOPMENT_EN.md#build-and-run).

Development environment variables are `NH_RS_MOCK_API=1` for network-free test data, `NH_RS_API_BASE_URL` to override the API base URL, and `NH_RS_IMAGE_HOSTS` for a comma-separated list of image mirrors.

System dependencies and detailed checks are listed in [docs/DEVELOPMENT_EN.md](docs/DEVELOPMENT_EN.md).

</details>

## 🔑 First launch and API key

Obtain an API key from nhentai and enter it on the first launch. The application validates it with `GET /user` and stores it in protected storage. See [docs/SECURITY_EN.md](docs/SECURITY_EN.md) for details.

## 🔐 Security

The API key is never stored in plaintext: Windows uses Credential Manager, Linux uses Secret Service, and Linux has an optional passphrase-encrypted age file. The key is not logged and is not written to settings or caches. See [docs/SECURITY_EN.md](docs/SECURITY_EN.md).

## 📚 Documentation

- [Architecture](docs/ARCHITECTURE_EN.md) — modules and data flow
- [API](docs/API_EN.md) — endpoints and models
- [Security](docs/SECURITY_EN.md) — key storage and threat model
- [User guide](docs/USER_GUIDE_EN.md) — user instructions
- [Build guide](BUILD_EN.md) — manual builds and package formats
- [Development](docs/DEVELOPMENT_EN.md) — development environment and tests
- [Changelog](CHANGELOG_EN.md) — release history
- [Contributing](CONTRIBUTING_EN.md) — development, translations and issue reports
- [Plan and progress](docs/PLAN_EN.md) · [progress details](docs/PROGRESS_EN.md)

The English UI and documentation were prepared with AI assistance and may contain errors. Please report corrections through an issue or pull request.

## 📄 License

The project is distributed under the MIT license; see [LICENSE](LICENSE).

## 🙏 Thanks

- [GPUI](https://www.gpui.rs/) — UI framework
- [gpui-component](https://github.com/longbridge/gpui-component) — component library
