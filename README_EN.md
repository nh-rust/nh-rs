<div align="center">

# nh-rs

**A fast desktop manga viewer for the nhentai API, built with Rust and GPUI**

![Rust](https://img.shields.io/badge/Rust-stable-orange?style=for-the-badge&logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GUI-GPUI-5B8DEF?style=for-the-badge)
![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20Windows-lightgrey?style=for-the-badge)
![Version](https://img.shields.io/badge/Version-v1.5.0-success?style=for-the-badge)

[Русский README](README.md)

</div>

> Unofficial client: it is not affiliated with the service and does not store or distribute content. The service content is intended for adults (18+).

## Features

- Gallery catalog, search, tags, artists, groups and saved filters.
- Details, page previews, vertical reader, single-page mode and RTL controls.
- Local bookmarks, reading history, offline cache, CBZ export and followed artists/groups.
- Account favorites, comments and profile reading through the API key.
- Dark and light themes, scaling, animations and language selection.
- Russian, English and System language modes. The built-in UI is fully translated into English, which is also used for unsupported system locales.
- Secure key storage through the OS keyring, with the documented Linux fallback.

## Screenshots

<details>
<summary>Show screenshot guidance</summary>

Add neutral screenshots made with `NH_RS_MOCK_API=1` to `docs/screenshots/`: the catalog, details page, reader, settings with the language switch, tags, following, profile and About screen. Do not include real pages, API keys, personal data or adult service content.

</details>

## Installation

Download a package for your platform from [GitHub Releases](https://github.com/nh-rust/nh-rs/releases/latest). See the [user guide](docs/USER_GUIDE_EN.md#installation) for setup and first launch. The source version is **1.5.0**; see the [changelog](CHANGELOG_EN.md#150---2026-12-27) for what changed.

## Build

See [BUILD_EN.md](BUILD_EN.md) and [docs/DEVELOPMENT_EN.md](docs/DEVELOPMENT_EN.md).

```bash
cargo run
```

Use `NH_RS_MOCK_API=1 cargo run` for a network-free UI run.

## Documentation

- [User guide](docs/USER_GUIDE_EN.md)
- [Architecture](docs/ARCHITECTURE_EN.md)
- [API](docs/API_EN.md)
- [Security](docs/SECURITY_EN.md)
- [Development](docs/DEVELOPMENT_EN.md)
- [Contributing](CONTRIBUTING_EN.md)
- [Changelog](CHANGELOG_EN.md)

The English UI and English documentation are AI-assisted translations and may contain errors. Please report corrections through an issue or pull request.

## License

MIT. See [LICENSE](LICENSE).
