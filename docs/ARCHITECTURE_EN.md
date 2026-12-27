# Architecture

> English translation of [ARCHITECTURE.md](ARCHITECTURE.md). This document is AI-assisted and may contain errors.

`AppView` owns navigation and the active GPUI entities. The shelf provides navigation for the catalog, saved items, following, tags, profile and settings. Screens communicate with `AppView` through notify/take flags. The UI depends on `MangaApi`, while the real API client and mock client stay behind that trait.

## Main modules

- `api/`: trait, nhentai client, mock client, models and safe user-facing errors.
- `secrets/`: keyring, Linux age passphrase file and session storage.
- `settings.rs`: non-secret TOML settings, including theme, scale, language, filters and reader modes.
- `images/`: CDN loading, decoding, resizing, memory cache and disk cache.
- `store.rs`: local bookmarks, history and followed tags.
- `export.rs`: atomic CBZ export.
- `ui/`: onboarding, catalog, details, reader, saved screens, tags, following, profile and settings.
- `ui/i18n.rs`: Russian and English UI keys, system locale detection and the translation coverage value.

## Data flow

```mermaid
flowchart LR
    UI[GPUI screens] --> ROOT[AppView]
    ROOT --> TRAIT[MangaApi trait]
    TRAIT --> HTTP[NhentaiClient / reqwest]
    TRAIT --> MOCK[MockMangaApi]
    DETAILS[Details and Reader] --> IMG[ImageLoader]
    IMG --> MEM[Memory cache]
    IMG --> DISK[Disk cache]
    IMG --> CDN[Image CDN]
    SETTINGS[Settings screen] --> TOML[settings.toml]
    SECRETS[Onboarding] --> KEYRING[OS keyring or age file]
```

Blocking keyring, encryption, disk and decoding operations run in the background executor. Network futures use `async_compat::Compat`. Reader loads are bounded by a semaphore and weak entity references make abandoned tasks no-ops.

## Localization

Settings store `language = "system"`, `"russian"` or `"english"`. System mode uses Russian for the `ru` locale and English otherwise. Changing the language saves the choice to `settings.toml`, updates GPUI's component locale, and redraws the window. Existing input fields refresh their placeholders without losing any draft text. Static strings use `ui::i18n`, and dynamic messages use full format strings for each language.
