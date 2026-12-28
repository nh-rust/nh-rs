# Architecture

[Русская версия](ARCHITECTURE.md)

> This document describes the application architecture. Implemented items are marked ✅; target items are marked 🚧 and refer to the corresponding stage in `PLAN.md`. This English translation is AI-assisted and may contain errors.

## Current state

`AppView` places `ui::shelf` next to the active section, except onboarding and the reader. The sidebar width is included when calculating grids. Section changes preserve `LibraryView`; clicking the logo recreates the catalog. **Resume** uses the normal `DetailsView` load and opens the reader after a successful response. Sidebar progress updates before background writes finish. `ui::theme` applies the selected palette to the shell and `gpui_component::Theme`. There is no extra title row above screens; each screen uses the available window area. The Linux window uses a shared desktop app ID to associate its window with the application-menu entry and taskbar icon.

`ui::scale` applies `Settings::ui_scale` (100%, 125% or 150%) to `gpui_component::Theme::font_size`; the GPUI root reads the theme’s `rem` size on each frame. Computed sizes such as sidebar width and catalog grid step use the same factor. Scale is reapplied after theme changes; typography and controls update without restart. Reader image size is based on the viewport and page proportions.

`ui::i18n` stores Russian keys and English translations for static strings; interpolated messages have complete templates for both languages through `tr_format!`. The `language` setting accepts `system`, `russian` or `english`. System mode selects Russian for the `ru` locale and English otherwise. Changing language saves to `settings.toml`, updates the GPUI component locale and redraws the window. Existing input placeholders update without losing draft text.

History shows up to 100 cover cards in a grid of up to ten columns. New records save the thumbnail path. For visible older records without one, previews request metadata by ID sequentially through `MangaApi`.

Catalog and details use `ui/previews.rs`: only visible thumbnails are loaded through the shared `ImageLoader`, using the `t1`–`t4` CDN pool (`NH_RS_PREVIEW_HOSTS` overrides it) and the shared disk cache. `AppView` draws **Home** above every screen; leaving the reader preserves the reading position just like **Back**.

On Details, the cover’s base size is 272×384 px and it stacks above the description on narrow windows. Page previews have two modes with base thumbnail widths of 100 and 200 px; cell width is recalculated for available space. The mode is saved as `details_previews_large` in `settings.toml`. Holding the left mouse button on a page card starts a half-second timer. `ImageLoader::load_full` then gets original bytes through the shared cache and decodes without a width limit. The full page is drawn in an absolute overlay until release; a short click opens it in the reader.

`AppView` stores up to 16 section transitions and a separate stack of canceled transitions. Back restores the screen entity, including search and grid state; Forward restores the canceled screen. Mouse side buttons use `MouseButton::Navigate`. The logo clears both stacks.

Catalog pagination repeats the header controls in a centered bottom panel; the page field navigates on Enter after range validation.

`FollowedView` persists between transitions. `followed.json` stores each follow’s filters, set of current IDs and set of unseen IDs. **Follow** starts the first check; **Refresh** sequentially checks all follows. Lists and catalog share `RequestPlan::for_tag`. After all pages arrive, a new snapshot replaces the old one and the set difference increments the counter. On error, the previous snapshot is kept. A view is marked as seen after its followed collection loads.

Stage 9a (CBZ export): galleries are exported as page ZIP archives (Comic Book ZIP) to a selected folder (`export_dir`, `export_skip_prompt`). `src/export.rs` provides `sanitize_stem` for safe filenames, `entry_name` (`{number:03}.{ext}`), and `CbzBuilder`, an incremental ZIP writer using `CompressionMethod::Stored` because page images are already compressed. A temporary file is renamed atomically and Drop cleans up interrupted exports. `ImageLoader::load_raw` returns original-quality bytes without decoding (disk → network, semaphore, mirror rotation). **Save CBZ** is on Details. The path is shown before and after export; failed pages are skipped and counted. Torrents are not implemented because nhentai v2 has no torrent endpoint.

Stage 8b (reading modes and offline cache): the reader supports continuous scrolling (`ReaderMode::Continuous`, virtualized `gpui::list`) and page mode (`ReaderMode::Page`, one page with **‹ Back** / **Next ›**, preloading current ±1). Mode and RTL (`reader_rtl`) live in `settings.toml`; header controls apply immediately and save through `Settings::save_reader_settings`. RTL reverses page-mode button order. Gallery details can save a complete local copy under Offline.

Stage 8a (bookmarks and history): local `src/store.rs` storage (`data_dir/bookmarks.json`, `data_dir/history.json`, atomic writes; corrupt file → empty list with a warning) and the **Favorites / History** screen (`ui/saved.rs`, buttons in the Library header). Details has a favorite toggle and **Resume from page N**; reader exit records the current page, with a history limit of 100.

Stage 7b (filter preset): a saved `settings.toml` preset for language, excluded tags and sorting applies to all actions. It compiles into `/search` (`language:<lang> -tag:<slug>…`); active filters route the catalog from `GET /galleries` to `/search`, and sorting is sent to `/search` and `/galleries/tagged`. Settings contains the editor. Stage 7a (tag lists/navigation): `ui/tags.rs` has tabs for tags, artists, groups, parodies, characters, categories and languages; `GET /tags/{type}` uses server pagination and prefix search. Clicking a tag opens Library in tag mode with `GET /galleries/tagged`; tags on Details are clickable. Stage 6 (settings/core polish): `ui/settings.rs` provides theme, filters, key change and logout; `ui/theme.rs` stores the dark/light §9 palette as a GPUI global without recreating screens. Key lifecycle (§6) reads keyring in the background at startup (Boot → Library/Onboarding/StorageChoice); lazy 401/403 validation on a content screen deletes the key and returns to Onboarding. The client retries one 429 when `Retry-After` is ≤ 5 seconds.

## Module structure

```text
src/
  main.rs              ✅ GPUI startup, AppView root and screen switching
  secrets/
    mod.rs             ✅ SecretStore trait, KeyringStore, SessionStore, store_for_backend
    error.rs           ✅ SecretsError (thiserror, no technical details)
    passphrase_file.rs ✅ Linux only: api-key.age (age + passphrase)
  api/
    mod.rs             ✅ MangaApi trait (10 methods), ApiHandle, AuthenticatedClient
    mock.rs            ✅ MockMangaApi: test data for every trait method
    client.rs          ✅ NhentaiClient: reqwest + rustls, token bucket and endpoints
    models.rs          ✅ Gallery, GalleryListItem, GalleryTitle, Tag, TagType, PageInfo,
                        Pagination (lazy deserializer), Profile, RandomGallery
    error.rs           ✅ ApiError (thiserror): Network/Unauthorized/RateLimited/BadResponse/Http
                        + user_message() for UI
  images/
    mod.rs             ✅ ImageLoader: memory → disk → network, i1–i4 mirror rotation
                        (FNV path hash), Semaphore(4), image decode, fast_image_resize
                        (2048 px threshold), RGBA→BGRA→RenderImage; load_raw for original
                        bytes; load_full for overlay resolution; ImageLoaderHandle = Arc<_>
                        NH_RS_IMAGE_HOSTS overrides mirrors
    cache.rs           ✅ MemoryCache (moka + own byte accounting) and DiskCache
                        (cache_dir, SHA-256 URL names, temp + rename)
  settings.rs         ✅ Settings/SecretBackend/ThemeSetting/Filters/ReaderMode/UiScale;
                        non-secret TOML, atomic writes; Filters compile to /search;
                        reader_mode/reader_rtl control reader modes
  store.rs            ✅ local bookmarks, reading history and followed tags in data_dir;
                        atomic writes, corrupt file → empty list, history limit 100
  export.rs           ✅ CBZ export: sanitize_stem, entry_name and CbzBuilder
                        (stored ZIP, temp + rename, Drop cleanup)
  ui/
    input.rs          ✅ shared single-line input focus handling
    scale.rs          ✅ theme scale and computed element sizes
    onboarding.rs     ✅ OnboardingView and StorageChoiceView
    library.rs        ✅ catalog, search, pagination, tag mode and filter routing
    details.rs        ✅ details, reader navigation, tags, bookmarks, offline and CBZ
    reader.rs         ✅ virtualized continuous reader, page mode, preload and history
    saved.rs          ✅ local favorites/history list and bookmark removal
    followed.rs       ✅ followed artists/groups and tag-catalog navigation
    settings.rs       ✅ theme, scale, filters, key lifecycle and language
    tags.rs           ✅ tag lists, prefix search, pagination and follow controls
    theme.rs          ✅ seven palettes; active palette in a GPUI global
    i18n.rs           ✅ Russian/English strings, locale selection and coverage value
```

Rules:

- All service code is behind `MangaApi`; the UI depends on the trait, not reqwest, for mocks, tests and possible service changes. Shared handle: `ApiHandle = Arc<dyn MangaApi>`.
- `MockMangaApi` provides test data and network-free UI development (`NH_RS_MOCK_API=1`).
- Access keys only through `secrets::SecretStore`. `expose_secret()` is limited to header construction and storage writes in `api::AuthenticatedClient` and storage backends.
- Single-line fields use shared `ui::input` helpers: after the normal Enter handler, focus is removed; clicking outside hides the cursor and outline without clearing the value. Clicking a neighboring field focuses it.

## Screens and navigation (stages 2–9b) ✅

```mermaid
flowchart TD
  START[Start] -->|secret_backend = keyring| BOOT[Boot: read keyring in background_executor]
  START -->|session / passphrase_file| OB[Onboarding: enter key]
  BOOT -->|key found| LIB[Library: catalog, search, pagination]
  BOOT -->|no entry| OB
  BOOT -->|store unavailable| CHOICE[Choose storage §6.2]
  OB -->|key valid and saved| LIB
  OB -->|store unavailable| CHOICE
  CHOICE -->|Retry keyring| BOOT
  CHOICE -->|Encrypted file, Linux only| OB2[Onboarding: key + passphrase twice]
  CHOICE -->|Do not save| OB3[Onboarding with session backend]
  OB2 -->|settings.toml: passphrase_file| OB
  OB3 -->|settings.toml: session| OB
  LIB -->|Click / Enter gallery card| DET[Details]
  DET -->|Read| READER[Reader]
  READER -->|Back| DET
  DET -->|Back| LIB
  LIB -->|Settings| SET[Settings]
  SET -->|Back| LIB
  SET -->|saved filters| LIB
  SET -->|Change key / Log out| OB
  LIB -->|Tags| TAGS[Tags, artists, groups, languages]
  TAGS -->|click tag| TAGLIB[Library: GET /galleries/tagged]
  TAGLIB -->|Back| LIB
  DET -->|click tag| TAGLIB
  LIB -->|Favorites / History| SAVED[Saved]
  SAVED -->|click item| DET
  SAVED -->|Back| LIB
  DET -->|Resume from page N| READER
  LIB -->|Following| FOLLOWED[Followed artists and groups]
  FOLLOWED -->|click tag| TAGLIB
  FOLLOWED -->|Back| LIB
  TAGS -->|Follow| FOLLOWSTORE[(data_dir/followed.json)]
  FOLLOWED -.-> FOLLOWSTORE
  LIB -.->|401/403 lazy validation| OB
  DET -.->|401/403 lazy validation| OB
  TAGS -.->|401/403 lazy validation| OB
```

The root `AppView` observes screen entities through `cx.observe`:

- Startup Boot: keyring backend → `secrets::read_keyring_key()` in the background (§6 step 2): key found → Library with lazy validation; `NoEntry` → Onboarding; storage error → StorageChoice.
- Onboarding reports `StorageUnavailable` → storage-choice screen; reports `KeySaved` → Library.
- StorageChoice records a selection → `apply_backend` writes `secret_backend` in `settings.toml` and recreates Onboarding with the new backend. The API implementation does not change; the backend controls only key storage. Choosing keyring (**Retry**, §6.2) queries storage through Boot again.
- Details **Back** → Library. **Read** with a loaded gallery containing pages → Reader.
- Reader **Back** → Details; the visited page is recorded through `store::record_reading` in the background (stage 8a), then the Reader entity is released and unfinished loads become no-ops.
- Library requests Settings → Settings, Tags → Tags, Favorites/History → Saved, and Following → Followed.
- Followed tag selection → `open_tagged_library`; **Back** → Library or Onboarding if Library no longer exists.
- Saved gallery selection → Details; **Back** → Library or Onboarding.
- Tags tag selection → `open_tagged_library`, recreating Library in tag mode. **Back** → Library or Onboarding.
- Details tag click → `open_tagged_library` (stage 7a).
- Settings theme selection → `apply_theme` (save settings, update global palette and call `gpui_component::Theme::change`, without recreating screens). Change key/logout → recreate Onboarding; logout removes the key in the background.

Lazy key validation (§6, stage 6): catalog/search/details/tag endpoints set `key_rejected` on `Unauthorized`; `AppView` observes those flags, deletes the key through the selected backend in the background and returns to Onboarding with a notice. Mock tests inject the response through `MockMangaApi::set_unauthorized`.

At startup, `ui::theme::init_components` chooses GPUI fonts (Segoe UI first on Windows). Family names are registered before component initialization, then both standard `ThemeRegistry` schemes are installed, so widgets do not probe missing families.

`ui/theme.rs` defines the two standard palettes (§9 of `AGENTS.md`) and the five additional palettes from the [theme specification](THEMES.md). `ThemeSetting` persists the choice in `settings.toml`, and `Theme::change` selects the corresponding light or dark GPUI base scheme. Screens read the active palette from a GPUI global through `current_palette(cx)` and redraw without being recreated. At startup the theme is applied before opening the window. The swatch in Settings uses the corresponding palette's accent and background. The reader has separate colors for its background and page tint; `page_tint_enabled` stores the user's preference.

Opening a gallery: click or press Enter on a Library card; `LibraryView` passes its ID to `AppView`, which opens Details. Cards use a scrollable grid of five columns, sized from window width.

`LibraryView` (stage 4) uses `GalleryDelegate` with server pagination: only the current page is in `items`, generation counters discard stale responses, and automatic search waits one second using `background_executor().timer`. `ListState::new` does not start a search, so the first catalog page loads explicitly in the screen constructor. Since stage 7a the delegate supports tag mode (`tag: Option<Tag>`): empty query → `GET /galleries/tagged`, non-empty → `GET /search` (search overrides the tag), clearing search returns to the tag list. Screen titles are **Catalog**, **Search** and **Tag: {name}**.

`TagsView` (stage 7a) has seven `TagType::ALL` tabs and name/count rows, server pagination (`‹` / `›`) and prefix search through `POST /tags/search` (up to 50 results, one-second delay or Enter). Generation counters discard stale responses. Tag selection uses the `tag_selected` take flag handled by `AppView::open_tagged_library`.

`SavedView` (stage 8a) has Favorites and History modes as tabs. It reads the local store when created and on mode changes; the files are small. Clicking a row sets the `open` take flag and `AppView` opens the gallery by ID; bookmarks also have a **Delete** action. No secrets are stored; records contain IDs, titles and counts. Writes are atomic through temp + rename.

Reading history is written on reader exit: `AppView` takes `ReaderView::history_entry` and calls `store::record_reading` in the background executor. **Resume from page N** opens `open_reader(gallery, Some(page))`; `ListState::scroll_to(ListOffset)` resolves its anchor on the first layout, so pages above it are not rendered.

`ReaderView` (stage 5) uses native `gpui::list` + `ListState` virtualization. Page heights are known from `PageInfo.width/height`, so placeholders reserve their space and scrolling does not jump. The next three pages are preloaded by the scroll handler (`set_scroll_handler`, `visible_range`) and when visible elements render; the `loading` set deduplicates requests. One `ImageLoaderHandle` (`Arc<ImageLoader>`) is shared by `AppView`, so page cache survives gallery changes. Decode and disk-cache work run in the background; results update on the main thread. On exit, an un-upgradable weak entity reference makes abandoned tasks no-ops.

Reading modes (stage 8b): `ReaderMode` in `settings.toml` is `Continuous` (the virtualized list) or `Page` (one page and **‹ Back** / **Next ›** controls with current ±1 preload through `spawn_load`; indexes clamp at the boundaries). Mode/RTL controls apply immediately and write through `Settings::save_reader_settings`, updating only two fields. RTL affects button order only in page mode. Returning to scrolling anchors the list at the current page.

Offline copies: `src/offline.rs` manages the shared `Downloads` entity. Background work saves original pages, JPEG previews and `gallery.json` to a staging directory. A completed copy is published with a rename to `data_dir/offline/<id>`. Startup restores its file index for `ImageLoader`. Details uses local metadata and Saved shows the shared grid. `ui::confirm` uses `WindowExt::open_dialog` and the active palette; after confirmation, `Downloads` clears files in the background. Cache clearing goes through `ImageLoader::clear_cache`; offline cleanup removes local pages, thumbnails and metadata and rebuilds the index.

Input fields (`InputState`) are created lazily in `render` because they need `&mut Window`, allowing screens to be recreated without a window. **Forgot password** resets the input entities. `LibraryView` is also created lazily because its `ListState` requires a window.

## Local web access (1.7.0)

The `local-web` Cargo feature includes `src/local_web/`, embedded web assets and
the Settings panel. `AppView` owns the `LocalAccess` entity, which starts an
HTTP/1.1 listener on a dedicated Tokio thread and closes connections on
revocation. `auth` handles one-time pairing and sessions, `network` restricts
the listener to one subnet, and `routes` serves a limited JSON API and embedded
HTML/CSS/JS. The browser talks only to this server. Routes reuse `MangaApi`,
`ImageLoader`, offline copies and `store`. Colors come from the GPUI palette;
the web catalog uses the desktop app's query rules and filters.

JSON stores are accessed through background tasks; bookmark and history locks
cover the read–modify–write operation to preserve concurrent changes. Channel
messages refresh open GPUI screens. Theme and language updates run on the GPUI
thread with a fresh authorization check. The listener does not handle the
account key or provide a general API proxy.

## Data flow

At the bottom of Settings, `ui::settings::about` shows Cargo metadata and the embedded changelog. Manual update checks call `updates::check` in the background through async-compat. A separate HTTP client without a nhentai key requests `GET https://api.github.com/repos/skadi-project/nh-rs/releases/latest`. Versions are compared by `tag_name`; the release URL opens in a browser.

`GalleryDelegate` displays its page immediately, then requests missing tags in batches of 100 IDs. If no author is found or some IDs remain unresolved, `ui::artists` requests gallery details sequentially with a pause. The screen keeps the received list until it closes, including a confirmed empty list. On network failure, cards remain usable and missing names can be requested again. Details and offline copies use `Gallery.tags` directly. History and favorites use saved names and perform the same fallback lookup for old records without them. Opening a gallery passes its detail names into the list from which it was opened.

```mermaid
flowchart LR
  UI[GPUI screens] -->|MangaApi trait| API[api::client reqwest]
  API -->|JSON| Models[models]
  UI -->|page URL| IMG[images]
  IMG -->|decode| Cache[images::cache]
  Cache -->|moka memory| Mem[(in-memory cache)]
  Cache -->|cache_dir| Disk[(disk cache)]
  Secrets[secrets::SecretStore] -->|SecretString| API
  UI -->|bookmarks, reading history| Store[store.rs]
  Store -->|data_dir JSON| Files[(bookmarks.json, history.json)]
```

Implemented stages 2–8b: UI → `MangaApi` trait (catalog, search, details, key validation, popular, random) → `NhentaiClient` (reqwest) → models; key storage → `secrets/`. Reader → `ImageLoader::load` (memory → disk → network, mirror rotation) → decoding → `RenderImage` in UI. Favorites/history use local `store.rs` (stage 8a, no API). Startup selects `MockMangaApi` when `NH_RS_MOCK_API=1`, otherwise `NhentaiClient` (`build_api` in `main.rs`); image mirrors use `NH_RS_IMAGE_HOSTS`.

## Threading model

- Blocking operations (keyring, age encryption, image decoding and disk cache) run on the background executor: `cx.spawn(async move |this, cx| ...)` with blocking work where required (stage 2), or `cx.background_executor().spawn(...)` (stages 4–5).
- reqwest futures (`ValidateKeyFuture`) are wrapped in `async_compat::Compat` and run on the GPUI executor.
- UI state changes only through `cx.spawn` + `entity.update(...)` on the main thread.
- Page loads are limited by `tokio::sync::Semaphore` (4) inside `ImageLoader`; a permit is held for network loading (§7).
- On screen exit, abandoned loads become no-ops because the reader’s weak entity reference cannot be upgraded after drop (§7 task cancellation).

Important GPUI 0.3 pattern: `cx.spawn(async move |this, cx| { ... })` takes an async closure, not a closure returning an async block. Do not capture `&mut Window`; captures must be `'static`.

## Platform differences

| Concern | Linux | Windows |
| --- | --- | --- |
| Key storage | Secret Service (keyring) | Credential Manager |
| Fallback storage | `passphrase_file` (age, §6.2 of `AGENTS.md`) | none (Retry / Do not save only) |
| UI platform | Wayland / X11 | Win32 |

All `passphrase_file` code is guarded by `#[cfg(target_os = "linux")]` and is not compiled on Windows. Matches over `SecretBackend` are exhaustive on both operating systems. Outside Linux, `passphrase_file` is mapped to `session` by `effective_backend` in `main.rs`.

macOS is unsupported; do not add `cfg(target_os = "macos")` code.

## Changes in 1.3.0

- `TagsView` saves sorting separately for each tab in `settings.toml` and shows all tags on the current API page in one vertically scrollable table. `FollowedView` shows up to 30 local records per page.
- Catalog, saved-item, tag, following and preview grids calculate columns from content width after subtracting sidebar, padding and gaps. Tag and following tables use up to five columns; rows start at the top of the grid.
- `FollowedView` and `SavedView` export local records to JSON in a directory selected through the GPUI system dialog.
- Import reads a selected JSON file and merges by gallery `id` or tag `tag_id` without replacing existing data.
- `ui::shelf` uses a shared per-window sidebar mode for navigation and content-width calculation. The toggle and logo are neighboring elements; in compact mode they are stacked.
- `AppView` forwards follow requests from `TagsView` and the artist catalog to `FollowedView` and synchronizes button state after changes/checks.
- `packaging/install-linux.sh` selects the latest GitHub Release asset and performs the matching installation/unpack operation.

## Changes in 1.4.0

- `MangaApi` provides account favorites, comments and public profile fields. `AppView` stores the current API key as `SecretString`, passes it to account screens and clears their history when the key changes or the user logs out. After returning from details, `SavedView` reloads the current account-favorites page; local bookmarks use `store`.
- `ProfileView` is used by the dedicated Profile screen and commenter cards. The account screen can reload `GET /user`; the avatar is then fetched separately without authorization. The browser receives only the nhentai settings URL.
- `GalleryAccount` displays comments through `MangaApi` and opens the comments section on the website through `App::open_url`.
- `updates::portable` matches the installation type to an official GitHub Release asset. Download checks size and SHA-256; for ZIP, only the executable is read. Replacement happens inside the install directory without elevation: atomic rename on Linux, previous-EXE backup and rollback on Windows. DEB, Flatpak, NSIS and MSI keep their normal installation mechanisms.
- Screen appearance uses GPUI `AnimationExt`. The sidebar changes width, toggle position and label opacity over 220 ms, passing its current width to grids. `animations_enabled` is saved in `settings.toml` and immediately applied through `App::set_reduce_motion`.
- Linux installer creates separate AppImage and ZIP `.desktop` shortcuts in the user menu. The uninstaller matches shortcuts to the selected install by `Exec` in the menu and desktop; DEB and Flatpak manage packaged shortcuts through their normal mechanisms.
## Version 1.6.0: gallery cards and connection

Trending now reuses the catalog view as a separate mode without server pagination. `ui/catalog_tags.rs` caches batched tag lookups for artist names and local trending filters. `ui/details.rs` groups tags from the gallery details: groups, parodies and characters appear separately, with the remaining tags listed below. Offline copies use the saved gallery details.

The tag catalog offers a follow button for artists and groups. For a standalone `group:…` search, the catalog finds the exact name through `MangaApi::search_tags` and passes the resolved tag ID to Following.

Screens share the first header row and Back button from `ui/components.rs`. Insets are relative to the content area. Saved lists, Following, Tags, Profile, and Settings share a heading component that keeps the title aligned with Back even when actions wrap to another line.

In `ui/reader.rs`, single-page mode overlays page-turn areas on the left and right edges of the reading area. They use the active theme's accent and appear only where a page turn is available. RTL swaps their actions. The highlight is independent of the page-tint setting.

`network.rs` holds the active connection for the API, images, avatars, and updates. Applying a proxy changes the clients used by new requests while retaining the cache and API rate limiter. `ui/connection.rs` is shared between onboarding and the adaptive Settings sections; credential storage and connection checks run in the background.

On Linux, `network/gsettings.rs` reads `org.gnome.system.proxy` through GIO. The manual route and bypass list are read at startup, during connection checks, and when applying settings. The API, images, and updates use the same applied route snapshot.
