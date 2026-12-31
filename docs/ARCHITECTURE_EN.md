# Architecture

[Русская версия](ARCHITECTURE.md)

> Architecture of nh-rs 1.8.3. See [PLAN_EN.md](PLAN_EN.md) for the development plan and history. This English translation is AI-assisted and may contain errors.

## Current state

Trending now reuses the catalog view as a separate mode without server pagination. `ui/catalog_tags.rs` caches batched tag lookups for artist names and local trending filters. `ui/details.rs` displays artists, groups, parodies, characters, categories, languages and general tags in separate groups. Offline copies use the saved gallery details.

The tag catalog offers a follow button for artists and groups. For a standalone `group:…` search, the catalog finds the exact name through `MangaApi::search_tags` and passes the resolved tag ID to Following.

Screens share the first header row from `ui/components.rs`. Saved lists, Following, Tags, Profile, and Settings share a heading component that keeps the title aligned with Back even when actions wrap to another line. On the gallery page, navigation, gallery actions, and comment controls switch to icons with tooltips based on the width remaining after the sidebar and the current UI scale.

In `ui/reader.rs`, single-page mode overlays page-turn areas on the left and right edges of the reading area where a page turn is available. RTL swaps their actions. Reading focus applies a separate AMOLED palette and hides the page-turn highlights while keeping the areas active. It leaves the current page and theme settings unchanged.

`network.rs` holds the active connection for the API, images, avatars, and updates. Applying a proxy changes the clients used by new requests while retaining the cache and API rate limiter. `ui/connection.rs` is shared between onboarding and the adaptive Settings sections; credential storage and connection checks run in the background.

On Linux, `network/gsettings.rs` reads `org.gnome.system.proxy` through GIO. The manual route and bypass list are read at startup, during connection checks, and when applying settings. The API, images, and updates use the same applied route snapshot.

The first launch screen uses the bundled `assets/logo.png`, offers a language switch before key entry and can suggest a supported system locale. The choice is saved in `settings.toml`. GPUI/WGPU does not impose a fixed 60 FPS application cap: frame presentation follows the platform graphics stack, and unchanged screens are not continuously redrawn.

`AppView` places `ui::shelf` next to the active section, except onboarding and the reader. The sidebar width is included when calculating grids. Section changes preserve `LibraryView` in the navigation stack; clicking the logo recreates the catalog with an empty stack. **Resume** uses the normal `DetailsView` load and opens the reader after a successful response. Sidebar progress updates before background writes finish. `ui::theme` applies the selected palette to the shell and `gpui_component::Theme`. There is no extra title row above screens; each screen uses the available window area. The Linux window uses a shared desktop app ID to associate its window with the application-menu entry and taskbar icon.

`ui::scale` applies `Settings::ui_scale` (100%, 125% or 150%) to `gpui_component::Theme::font_size`; the GPUI root reads the theme’s `rem` size on each frame. Computed sizes such as sidebar width and catalog grid step use the same factor. Scale is reapplied after theme changes; typography and controls update without restart. Reader image size is based on the viewport and page proportions.

`ui::i18n` stores Russian keys and English translations for static strings; interpolated messages have complete templates for both languages through `tr_format!`. The `language` setting accepts `system`, `russian` or `english`. System mode selects Russian for the `ru` locale and English otherwise. Changing language saves to `settings.toml`, updates the GPUI component locale and redraws the window. Existing input placeholders update without losing draft text.

History shows up to 100 cover cards in a grid of up to ten columns. New records save the thumbnail path. For visible older records without one, previews request metadata by ID sequentially through `MangaApi`.

Catalog and details use `ui/previews.rs` to load thumbnails as they are rendered through the shared `ImageLoader`, using the `t1`–`t4` CDN pool (`NH_RS_PREVIEW_HOSTS` overrides it) and the shared disk cache. The sidebar logo returns to the catalog. The reader has no sidebar; its **Home** and **Back** buttons save the reading position through `AppView::close_reader`.

On Details, the cover’s base size is 272×384 px and it stacks above the description on narrow windows. Page previews have two modes with base thumbnail widths of 100 and 200 px; cell width is recalculated for available space. The mode is saved as `details_previews_large` in `settings.toml`. Holding the left mouse button on a page card starts a half-second timer. `ImageLoader::load_full` then gets original bytes through the shared cache and decodes without a width limit. The full page is drawn in an absolute overlay until release; a short click opens it in the reader.

`AppView` stores up to 16 section transitions and a separate stack of canceled transitions. Back restores the screen entity, including search and grid state; Forward restores the canceled screen. Mouse side buttons use `MouseButton::Navigate`. The logo clears both stacks.

Catalog pagination repeats the header controls in a centered bottom panel; the page field navigates on Enter after range validation.

`FollowedView` persists between transitions. `followed.json` stores each follow’s filters, set of current IDs and set of unseen IDs. **Follow** starts the first check; **Refresh** sequentially checks all follows. Lists and catalog share `RequestPlan::for_tag`. After all pages arrive, a new snapshot replaces the old one and the set difference increments the counter. On error, the previous snapshot is kept. A view is marked as seen after its followed collection loads.

**Save CBZ** on Details exports a gallery to the selected folder (`export_dir`, `export_skip_prompt`). In `src/export.rs`, `sanitize_stem` creates a safe filename, `entry_name` names each page (`{number:03}.{ext}`), and `CbzBuilder` writes the compressed images to ZIP with `CompressionMethod::Stored`. The finished archive is published by renaming the temporary file; `Drop` removes unfinished files. `ImageLoader::load_raw` gets original bytes from the offline copy, disk cache, or CDN (using the semaphore and mirror rotation). A failed page download is counted and export continues. If every download fails or a ZIP write fails, no archive is saved.

Stage 8b (reading modes and offline cache): the reader supports continuous scrolling (`ReaderMode::Continuous`, virtualized `gpui::list`) and page mode (`ReaderMode::Page`, one page with **‹ Back** / **Next ›**, preloading current ±1). Mode and RTL (`reader_rtl`) live in `settings.toml`; header controls apply immediately and save through `Settings::save_reader_settings`. RTL reverses page-mode button order. Gallery details can save a complete local copy under Offline.

In `images/cache.rs`, one mutex-protected FIFO owns the images and enforces both byte and entry limits (up to 16,384 entries). Moka indexes URLs through `Weak<DecodedImage>`, so deferred maintenance cannot retain pixel buffers. Views can keep their own `Arc` after eviction.

Bookmarks and reading history use `data_dir/bookmarks.json` and `data_dir/history.json` (`src/store.rs`, atomic writes; corrupt files are treated as empty lists with a warning). Both sections are accessible from the sidebar. Details has separate controls for local bookmarks and account favorites, and **Resume** opens the last page read.

The preset in `settings.toml` stores language, excluded tags, a page-count condition and sorting. `RequestPlan` sends catalog and tagged queries to `/search` when the preset restricts the results; sorting is a parameter to `/search` and `/galleries/tagged`. Trending now keeps the service order and applies constraints locally. The client retries a 429 once when `Retry-After` is no more than five seconds.

## Main modules

```text
src/
  main.rs              ✅ GPUI startup, AppView root and screen switching
  secrets/
    mod.rs             ✅ SecretStore trait, KeyringStore, SessionStore, store_for_backend
    error.rs           ✅ SecretsError (thiserror, no technical details)
    passphrase_file.rs ✅ Linux only: api-key.age (age + passphrase)
  api/
    mod.rs             ✅ MangaApi trait: catalog, tags, galleries and account operations
    mock.rs            ✅ MockMangaApi: test data for every trait method
    client.rs          ✅ NhentaiClient: reqwest + rustls, token bucket and endpoints
    models.rs          ✅ Gallery, GalleryListItem, GalleryTitle, Tag, TagType, PageInfo,
                         Pagination (envelope or array), PublicProfile, RandomGallery (tests)
    error.rs           ✅ ApiError: network, connection, authorization and response errors;
                         user_message() for UI
  images/
    mod.rs             ✅ ImageLoader: memory → offline copy → disk → network, i1–i4 mirror rotation
                        (FNV path hash), Semaphore(4), image decode, fast_image_resize
                        (2048 px threshold), RGBA→BGRA→RenderImage; load_raw for original
                        bytes; load_full for overlay resolution; ImageLoaderHandle = Arc<_>
                        NH_RS_IMAGE_HOSTS overrides mirrors
    cache.rs           ✅ MemoryCache (moka + own byte accounting) and DiskCache
                        (cache_dir, SHA-256 URL names, temp + rename)
  network.rs          ✅ shared route for API, images and updates; Linux network/gsettings.rs
  desktop/            ✅ system tray, window lifecycle and login startup
  settings.rs         ✅ non-secret TOML, atomic writes, filters and reader settings
  offline.rs          ✅ download management, offline metadata and image index
  updates.rs          ✅ GitHub release check and edition selection; updates/portable.rs installs
  local_web/          ✅ optional server, sessions, HTTP routes and embedded web frontend
  store.rs            ✅ local bookmarks, reading history and followed tags in data_dir;
                        atomic writes, corrupt file → empty list, history limit 100
  export.rs           ✅ CBZ export: sanitize_stem, entry_name and CbzBuilder
                        (stored ZIP, temp + rename, Drop cleanup)
  ui/
    mod.rs            ✅ default and additional GPUI icon assets
    input.rs          ✅ shared single-line input focus handling
    scale.rs          ✅ theme scale and computed element sizes
    onboarding.rs     ✅ OnboardingView and StorageChoiceView
    shelf.rs          ✅ sidebar navigation and grid sizing
    library.rs        ✅ LibraryView, GalleryDelegate, RequestPlan: catalog, search,
                        pagination, tag collections and filters
    details.rs        ✅ DetailsView: tags, bookmark, offline copy, CBZ, preview and reader;
                        details/account.rs handles favorites and comments
    reader.rs         ✅ ReaderView: virtualized scrolling, page mode, preload, RTL,
                        reading focus and history snapshot
    saved.rs          ✅ bookmarks, history, offline copies and account favorites
    followed.rs       ✅ followed artists/groups and tag-catalog navigation
    settings.rs       ✅ settings; settings/about.rs for release checks, settings/local_access.rs for the server
    connection.rs     ✅ proxy settings before sign-in and from Settings
    profile.rs        ✅ account profile and commenter profiles
    tags.rs           ✅ tag lists, prefix search, pagination and follow controls
    theme.rs          ✅ seven palettes; active palette in a GPUI global
    i18n.rs           ✅ Russian and English strings and locale selection
```

Rules:

- All service code is behind `MangaApi`; the UI depends on the trait, not reqwest, for mocks, tests and possible service changes. Shared handle: `ApiHandle = Arc<dyn MangaApi>`.
- `MockMangaApi` provides test data and network-free UI development (`NH_RS_MOCK_API=1`).
- `AppView` keeps the current key as a `SecretString`. Persistent storage uses `secrets::SecretStore`; `api::AuthenticatedClient` builds the authorization header for account operations.
- Single-line fields use shared `ui::input` helpers: after the normal Enter handler, focus is removed; clicking outside hides the cursor and outline without clearing the value. Clicking a neighboring field focuses it.

## Screens and navigation

```mermaid
flowchart TD
  START[Start] -->|keyring| BOOT[Read stored key]
  START -->|session or passphrase_file| OB[Onboarding]
  BOOT -->|key found| LIB[Catalog]
  BOOT -->|no entry| OB
  BOOT -->|store unavailable| CHOICE[Choose storage]
  OB -->|key valid and saved| LIB
  OB -->|choose storage or save fails| CHOICE
  OB -->|Configure proxy| CONNECTION[Connection]
  CONNECTION -->|Back| OB
  CHOICE -->|Retry keyring| BOOT
  CHOICE -->|Session or encrypted file on Linux| OB
  LIB -->|Gallery card| DET[Details]
  DET -->|Read or resume| READER[Reader]
  READER -->|Back| DET
  LIB -->|Sidebar| POP[Trending now]
  POP -->|Gallery card| DET
  LIB -->|Sidebar| SET[Settings]
  SET -->|Change key / Log out| OB
  LIB -->|Sidebar| TAGS[Tags]
  TAGS -->|Select tag| TAGLIB[Tag catalog]
  DET -->|Select tag| TAGLIB
  TAGLIB -->|Gallery card| DET
  LIB -->|Sidebar| SAVED[Bookmarks, history, offline, nhentai favorites]
  LIB -->|Sidebar| PROFILE[Account profile]
  SAVED -->|Gallery card| DET
  LIB -->|Sidebar| FOLLOWED[Following]
  FOLLOWED -->|Select tag| TAGLIB
```

The root `AppView` observes screen entities through `cx.observe`:

- At startup, `secrets::read_keyring_key()` runs in the background executor. A stored key opens Library with lazy validation; a missing entry opens Onboarding, and a storage error opens StorageChoice.
- Onboarding reports `StorageUnavailable` → storage-choice screen; reports `KeySaved` → Library.
- StorageChoice records a selection → `apply_backend` writes `secret_backend` in `settings.toml` and recreates Onboarding with the new backend. The API implementation does not change; the backend controls only key storage. Choosing keyring (**Retry**, §6.2) queries storage through Boot again.
- Details **Back** restores the previous screen from the navigation stack. **Read** with a loaded gallery containing pages opens Reader.
- Reader **Back** calls `AppView::back`. The root view releases Reader, saves the visited page with `store::record_reading` in the background and returns to Details.
- The sidebar opens Settings, Tags, Profile, Following or the selected Saved section. `AppView` keeps the previous screen on the navigation stack.
- Selecting a tag in `FollowedView`, `TagsView`, or `DetailsView` calls `open_tagged_library`. `AppView` consumes `pending_tag` when creating `LibraryView::tagged`.
- Selecting a card in `SavedView` opens Details. **Back** in the catalog and sidebar sections restores the previous screen from the stack or opens a fresh catalog if the stack is empty.
- Settings theme selection → `apply_theme` (save settings, update global palette and call `gpui_component::Theme::change`, without recreating screens). Change key/logout → recreate Onboarding. On logout `OnboardingView` waits for `secrets::try_delete_stored_key` in the background. Failure offers a retry; success opens the sign-in form.

Lazy key validation: catalog, details, tags and following views can report `key_rejected` after a 401/403. `AppView` deletes the key through the selected backend in the background and returns to Onboarding with a notice. Mock tests inject the response through `MockMangaApi::set_unauthorized`.

At startup, `ui::theme::init_components` chooses GPUI fonts (Segoe UI first on Windows). Family names are registered before component initialization, then both standard `ThemeRegistry` schemes are installed, so widgets do not probe missing families.

`ui/theme.rs` defines the two standard palettes (§9 of `AGENTS.md`) and the five additional palettes from the [theme specification](THEMES.md). `ThemeSetting` persists the choice in `settings.toml`, and `Theme::change` selects the corresponding light or dark GPUI base scheme. Screens read the active palette from a GPUI global through `current_palette(cx)` and redraw without being recreated. At startup the theme is applied before opening the window. The swatch in Settings uses the corresponding palette's accent and background. The reader has separate colors for its background and page tint; `page_tint_enabled` stores the user's preference.

Clicking or pressing Enter or Space on a Library card passes its ID to `AppView`, which opens Details. The scrollable grid fits up to five columns in normal mode and seven in compact mode, depending on available content width.

`LibraryView` uses `GalleryDelegate` for server pagination: only the current page is in `items`, generation counters discard stale responses, and automatic search waits one second using `background_executor().timer`. Enter searches immediately. The first page loads when the screen is created. A non-empty query overrides the current tag and uses `/search`. With an empty query, `RequestPlan` uses `GET /galleries/tagged` for an unrestricted tag list or adds the tag and filters to a `/search` query.

`TagsView` (stage 7a) has seven `TagType::ALL` tabs and name/count rows, server pagination (`‹` / `›`) and prefix search through `POST /tags/search` (up to 50 results, one-second delay or Enter). Generation counters discard stale responses. Tag selection uses the `tag_selected` take flag handled by `AppView::open_tagged_library`.

`SavedView` reuses one grid across four separate sections: bookmarks and history use `store.rs`, offline copies use `Downloads`, and nhentai favorites are fetched page by page through `MangaApi` with the account key. Clicking a card opens its gallery by ID. The local JSON files contain no keys.

Reading history is written on reader exit: `AppView` takes `ReaderView::history_entry` and calls `store::record_reading` in the background executor. **Resume from page N** passes the starting page to `open_reader(gallery, Some(page))`; `ListState::scroll_to(ListOffset)` anchors the scrolling list, and page mode uses that page as the current page. `AppView::open_reader` reads `Settings` once and passes a reference to `ReaderView::new`, which copies the mode, RTL and page tint settings.

`ReaderView` uses `gpui::list` and `ListState` for virtualization. Placeholders reserve space based on the viewport width and `PageInfo` aspect ratio, with a fallback height when dimensions are missing. The scroll handler keeps the previous page, the visible range and three pages ahead. Layout may request additional pages for measurement. Page mode keeps the current page and its neighbors. `loading` holds one GPUI task per index. `AppView` shares one `ImageLoaderHandle` (`Arc<ImageLoader>`), so the page cache survives gallery changes. Decode and disk-cache work run in the background and apply results on the main thread. The reader releases distant images and cancels tasks outside the current range. Releasing the entity cancels remaining tasks. Requests may already have reached the server, and synchronous decoding in progress can finish.

Reading modes (stage 8b): `ReaderMode` in `settings.toml` is `Continuous` (the virtualized list) or `Page` (one page and **‹ Back** / **Next ›** controls; `spawn_load` also loads available adjacent pages). Mode/RTL controls apply immediately and write through `Settings::save_reader_settings`, updating only two fields. In page mode, RTL changes button order and swaps the page-turn areas. When switching back to scrolling, `ListState::scroll_to` anchors the list if the current page is past the first.

Offline copies: `src/offline.rs` manages the shared `Downloads` entity. Background work saves original pages, JPEG previews and `gallery.json` to a staging directory. A completed copy is published with a rename to `data_dir/offline/<id>`. Startup restores its file index for `ImageLoader`. Details uses local metadata and Saved shows the shared grid. `ui::confirm` uses `WindowExt::open_dialog` and the active palette; after confirmation, `Downloads` clears files in the background. Cache clearing goes through `ImageLoader::clear_cache`; offline cleanup removes local pages, thumbnails and metadata and rebuilds the index.

Input fields (`InputState`) are created lazily in `render` because they need `&mut Window`, allowing screens to be recreated without a window. **Forgot password** resets the input entities. `LibraryView` is also created lazily so it can create the search and page-number fields with the window.

## Local web access (1.7.0)

The `local-web` Cargo feature includes `src/local_web/`, embedded web assets and
the control panel. The `minimum` variant shows Local access as disabled.
`AppView` owns the `LocalAccess` entity. `server` starts HTTP/1.1 on a random
port on the selected private IPv4 address on a dedicated Tokio thread;
`network` determines eligible interfaces and the client subnet. Returning to
Onboarding stops the server. `auth` manages two-minute, single-use invitations
and sessions. Revocation closes connections and clears the invitation, leaving
the listener available for a new pairing. `routes` serves the JSON API and
embedded HTML/CSS/JS. The browser talks only to this server. Routes reuse `MangaApi`,
`ImageLoader`, offline copies and `store`. Colors come from the GPUI palette;
the web catalog uses the desktop app's query rules and filters. It shows up to
two cards per row and resolves
artist names through `GET /tags/ids` in batches of 100 and caches the results.
Cards remain available when tag metadata is unavailable; bookmarks and history
use names from their local records. When a card thumbnail is missing or fails,
the browser requests a cover by gallery ID; the server tries the local preview,
cover, thumbnail and first page. Page previews use a local or CDN thumbnail
before falling back to the page image.

Web routes access JSON stores through `spawn_blocking`; bookmark and history locks
cover the read–modify–write operation to preserve concurrent changes. Channel
messages refresh open GPUI screens. Theme and language updates run on the GPUI
thread with a fresh authorization check. The gallery page loads comments
automatically through `GET /api/gallery/{id}/comments`, which returns author
names, bodies, timestamps and a page count. Comment and favorite requests go
through `AppView`, which uses the current key without sending it to the browser.

The web reader (`local_web/web/app.js`) requests images from the local server.
Continuous scrolling uses lazy-loading images; page mode displays one page and
RTL reverses the page-turn sides. The desktop reader mode is the default until a
choice is saved in `localStorage` for the current address and port. Reading focus applies
the AMOLED palette to the current screen only. Progress is sent to shared
history after a short delay and when leaving the reader.

## System tray and window lifecycle

`src/desktop/` owns `AppView` separately from the native window and dispatches tray actions on GPUI's main thread. Closing to tray destroys the native window while retaining the screen, navigation and background work in the same entity. Open nh-rs creates a window around that entity. If the Linux panel goes away, the app restores the hidden window.

Linux exports a StatusNotifierItem/DBusMenu icon and menu via `ksni`. Windows uses `tray-icon`. Monochrome menu icons are rasterized from shared SVG outlines. Preferences are under `[tray]` in `settings.toml`. Login startup uses the user's XDG Autostart entry, Flatpak's Background portal or the Windows `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` key. A failed OS change leaves the preferences unsaved.

Tray cache clearing uses the same `Downloads` operation as the Storage section. The tray checks the stable release for the installed edition; clicking the GPUI system notification or selecting it in the tray sends the result to About. Sign-out waits for API key removal before quitting.

The `local-web` tray action and Settings share LAN interface selection. `local_web_default_address` stores the IPv4 address, while the subnet mask comes from the current interface list. With no saved address, a sole available address is selected automatically; if a saved address disappears, nh-rs asks the user to choose. An address is saved only after a successful start with the checkbox selected.

When the window is hidden, `local_web/browser_qr.rs` serves the QR on a separate `127.0.0.1` HTTP listener at a random path with `Cache-Control: no-store`. The page uses the GPUI palette selected when it opens. Its inline styles from `local_web/web/qr.css` are allowed by a CSP hash, and the logo and QR are embedded in the response. Viewing the page on the PC does not consume the invitation; pairing on a phone does.

## Data flow

`network::read_body` checks the total before appending each chunk. See [API_EN.md](API_EN.md) for API and image limits. GitHub release metadata is limited to 1 MiB, separately from downloads. `images/limits.rs` also bounds local image reads. Before decoding reader pages, full previews and offline thumbnails, dimensions are checked against 16,384 per side and 32 million pixels. The 256 MiB per-page budget covers the encoded file, RGBA and the larger of the decoded raster and RGBA. The decoder receives the remainder after file and raster reservations. Library scratch buffers, concurrent pages, GPU allocations and the cache can increase total process memory.

`GalleryDelegate` displays its page immediately, then requests missing tags in batches of 100 IDs. If no author is found or some IDs remain unresolved, `ui::artists` requests gallery details sequentially with a pause. The screen keeps the received list until it closes, including a confirmed empty list. On network failure, cards remain usable and missing names can be requested again. Details and offline copies use `Gallery.tags` directly. Local bookmarks and history use saved names and can look up details for older records without them. When details load, `AppView` passes tags to the catalog and artist names to the local bookmarks or history list if it has a matching card.

```mermaid
flowchart LR
  UI[GPUI screens] -->|MangaApi trait| API[api::client reqwest]
  Browser[Browser] -->|HTTP on LAN| Web[local_web]
  Web -->|public MangaApi calls| API
  Web -->|account operations and appearance writes| UI
  Web --> IMG
  Web --> Store
  API -->|JSON| Models[models]
  UI -->|page URL| IMG[images]
  IMG --> Cache[images::cache]
  IMG --> Offline[Offline copies]
  IMG --> CDN[Image CDN]
  Cache -->|moka memory| Mem[(in-memory cache)]
  Cache -->|cache_dir| Disk[(disk cache)]
  Secrets[secrets::SecretStore] -->|loads key| UI
  UI -->|SecretString for account calls| API
  UI -->|bookmarks, reading history| Store[store.rs]
  Store -->|data_dir JSON| Files[(bookmarks.json, history.json)]
```

`build_api` in `main.rs` selects `MockMangaApi` when `NH_RS_MOCK_API=1` and `NhentaiClient` otherwise. The desktop reader gets `RenderImage` from `ImageLoader`. Web pages and CBZ export use original bytes without decoding or consulting the `RenderImage` cache.

## Checking and installing updates

About shows the Cargo version and the embedded changelog in the selected language. `updates::check` compares the SemVer in `tag_name` from `GET https://api.github.com/repos/nh-rust/nh-rs/releases/latest`. The check runs in the background through `async_compat`, using the active proxy settings without the nhentai key.

Regular updates select the variant according to the compiled `local-web` feature. The explicit switch from `minimum` in **Settings → About** allows the same stable version when a compatible `local-web` asset is available. `updates::portable` matches the exact asset name, URL and format for an AppImage, a standalone BIN/EXE with its release filename, or a ZIP with `nh-rs-portable.txt`. It verifies file size and SHA-256 before replacing the executable; only that file is extracted from ZIP. Linux uses an atomic rename, while Windows backs up the previous EXE for rollback. For DEB, Flatpak, NSIS and MSI, About offers a link to the release for installation through the normal mechanism.

The [`install-linux.sh`](../packaging/install-linux.sh) and [`install.bat`](../packaging/windows/install.bat) scripts ask for the edition first (Enter selects `local-web`), then for the format, and download the matching asset. Both editions use the same installed executable name.

## Threading model

- Startup key reads, key removal on logout or rejection, and desktop reader page loading and decoding use the background executor. `OnboardingView::submit` saves a validated key through a blocking backend call inside `cx.spawn` on the GPUI thread. **Forgot password** removes the key file on the same thread.
- reqwest calls from GPUI use `async_compat::Compat`. The web server already runs inside Tokio: JSON stores and local metadata reads use `spawn_blocking`, and raw image loads call `ImageLoader` directly, including its synchronous cache reads and writes.
- UI state changes on the main thread. Async tasks apply their results through `cx.spawn` and `entity.update(...)`.
- Page loads are limited by `tokio::sync::Semaphore` (4) inside `ImageLoader`; a permit is held for network loading (§7).

Important GPUI 0.3 pattern: `cx.spawn(async move |this, cx| { ... })` takes an async closure, not a closure returning an async block. Do not capture `&mut Window`; captures must be `'static`.

## Platform differences

| Concern | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Key storage | Secret Service (keyring) | Credential Manager | Keychain (keyring `apple-native`) |
| When keyring is unavailable | Retry, `passphrase_file` (age, [AGENTS.md](../AGENTS.md), §6.2), or session | Retry or session | Retry or session |
| UI platform | Wayland / X11 | Win32 | AppKit (`gpui_platform`) |
| System proxy | GSettings + environment variables | System settings (reqwest) | SCDynamicStore (reqwest `system-proxy`); PAC and automatic discovery are not supported |
| Tray / autostart / portable updates | Available | Available | Disabled: no-ops in `platform` modules, settings items hidden |

All `passphrase_file` code is guarded by `#[cfg(target_os = "linux")]` and is not compiled on Windows or macOS. Matches over `SecretBackend` are exhaustive on all three operating systems. Outside Linux, `passphrase_file` is mapped to `session` by `effective_backend` in `main.rs`.

macOS is a beta with core scope (1.9.0): `cfg(target_os = "macos")` code is added pointwise (`platform` modules for tray/autostart/portable are no-ops; UI-text branches for proxy and key storage). Platform-capable features (bookmarks, history, follows, CBZ export) stay in the macOS binary and are not hidden. macOS builds and checks run only in CI (`macos.yml`, native runners); see `docs/plan.md`.

## Changes in 1.3.0

- `TagsView` saves sorting separately for each tab in `settings.toml` and shows all tags on the current API page in one vertically scrollable table. `FollowedView` shows up to 30 local records per page.
- Catalog, saved-item, tag, following and preview grids calculate columns from content width after subtracting sidebar, padding and gaps. Tag and following tables use up to five columns; rows start at the top of the grid.
- `FollowedView` and `SavedView` export local records to JSON in a directory selected through the GPUI system dialog.
- Import reads a selected JSON file and merges by gallery `id` or tag `tag_id` without replacing existing data.
- `ui::shelf` uses a shared per-window sidebar mode for navigation and content-width calculation. The toggle and logo are neighboring elements; in compact mode they are stacked.
- `AppView` forwards follow requests from `TagsView` and the artist catalog to `FollowedView` and synchronizes button state after changes/checks.

## Changes in 1.4.0

- `MangaApi` provides account favorites, comments and public profile fields. `AppView` stores the current API key as `SecretString`, passes it to account screens and clears their history when the key changes or the user logs out. After returning from details, `SavedView` reloads the current account-favorites page; local bookmarks use `store`.
- `ProfileView` is used by the dedicated Profile screen and commenter cards. The account screen can reload `GET /user`; the avatar is then fetched separately without authorization. The browser receives only the nhentai settings URL.
- `GalleryAccount` displays comments through `MangaApi` and opens the comments section on the website through `App::open_url`.
- Screen appearance uses GPUI `AnimationExt`. The sidebar changes width, toggle position and label opacity over 220 ms, passing its current width to grids. `animations_enabled` is saved in `settings.toml` and immediately applied through `App::set_reduce_motion`.
- Linux installer creates separate AppImage and ZIP `.desktop` shortcuts in the user menu. The uninstaller matches shortcuts to the selected install by `Exec` in the menu and desktop; DEB and Flatpak manage packaged shortcuts through their normal mechanisms.
