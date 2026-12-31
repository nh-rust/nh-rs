# Development Plan

[Русская версия](PLAN.md)

> This plan was created at stage 0 from section 12 of `AGENTS.md`. The composition and order of stages change only by agreement with the user (recorded in the decision log, section 18 of `AGENTS.md`). This English translation is AI-assisted and may contain errors.

## Stage 0 — Bootstrap

**Goal:** the repository skeleton and tracking documents exist, and the project builds.

**Tasks:**

- [x] `git init` / `main` branch (the repository already existed)
- [x] `cargo init` (completed earlier); rename the package to `nh-rs`
- [x] Create `.gitignore` with the required entries from section 14 of `AGENTS.md`
- [x] Create `PLAN.md`, `PROGRESS.md`, `CHANGELOG.md` and the `docs/` skeleton
- [x] Update `README.md` from the section 16 template
- [x] Create the first commit and `stage-0` tag

**Definition of done:**

- [x] `cargo build` passes
- [x] `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
- [x] `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
- [x] Documents are created and committed; `stage-0` tag exists

**Dependencies:** none

**Risks and questions:** GPUI requires system packages (section 10); some development packages may be absent on a given machine, so the actual build is the source of truth.

## Stage 1 — Spike

**Goal:** an empty GPUI window with Input and Button starts, and working crate versions are recorded.

**Tasks:**

- [x] Select a `gpui-component` version compatible with `gpui` 0.3.x
- [x] Pin `gpui`, `gpui_platform` and component versions (`=x.y.z`)
- [x] Create a GPUI window with Input and Button and run it on Linux
- [x] Run `cargo tree -d`; no duplicate `gpui`
- [x] Record working versions in `docs/DEVELOPMENT.md`
- [x] Create the commit and `stage-1` tag

**Definition of done:**

- [x] The window opens on Linux; Windows is recorded as not checked when unavailable
- [x] The general Definition of Done is satisfied

**Dependencies:** stage 0

**Risks and questions:** GPUI is below 1.0 and may have version conflicts; ask the user if the ecosystem versions conflict.

## Stage 2 — Secrets and onboarding

**Goal:** the API key is entered on first launch and stored securely (keyring, with a Linux fallback).

**Tasks:**

- [x] `secrets/`: `SecretStore` trait and keyring backends (Linux Secret Service / Windows Credential Manager)
- [x] Linux-only `passphrase_file` fallback (age + passphrase, section 6.2)
- [x] `session` mode (in-memory key with zeroization)
- [x] Onboarding screen (masked input, `GET /user` validation) and storage-choice screen
- [x] `settings.toml`: `secret_backend` and non-secret settings
- [x] Tests: key absent from Debug/Display/logs; age round trip; mode 0600
- [x] Everything runs on `MockMangaApi`
- [x] Create the commit and `stage-2` tag

**Definition of done:** key is entered, validated and saved; logout is the stage 6 UI; `SecretStore::delete` is ready; secrets tests pass; the general Definition of Done is satisfied.

**Dependencies:** stage 1

**Risks and questions:** Secret Service availability on the development machine.

## Stage 3 — Mock application skeleton

**Goal:** Library → Details navigation works on test data.

**Tasks:**

- [x] `MangaApi` trait and `MockMangaApi` with test data (implemented ahead during stage 2)
- [x] Serde models (`Gallery`, `Page` from stage 2; pagination and tags from stage 4)
- [x] Library catalog/search with pagination by 25 and Details with description/page list
- [x] Navigation through `cx.observe` and `cx.subscribe` on `ListEvent`
- [x] Create the commit and `stage-3` tag

**Definition of done:** Onboarding → Library → Details → Library works on mocks; the general Definition of Done is satisfied.

**Dependencies:** stage 2

## Stage 4 — Real API

**Goal:** the application works with the live nhentai v2 API.

**Tasks:**

- [x] reqwest/rustls client implementing `MangaApi`
- [x] `/user`, `/galleries`, `/search` (recorded live responses use `/search`, not `/galleries/search`), `/galleries/{id}`, popular and random
- [x] `ApiError` and 429 + `Retry-After` handling, capped at 60 seconds; automatic backoff was moved to stage 6
- [x] Token-bucket rate limiting: 120 requests / 60 seconds, refusal when empty
- [x] wiremock integration tests (about 19 client tests plus serde tests for recorded live responses)
- [x] Synchronize `docs/API.md` with the client
- [x] Create the commit and `stage-4` tag

**Definition of done:** catalog, search and details open against the live API. The checks use wiremock tests and recorded live response schemas from the nhentaipy reference client (`payloads/`). The wiremock tests pass and the general Definition of Done is satisfied.

**Dependencies:** stage 3

**Note:** lazy startup key validation (keyring read → 401/403 → onboarding, §6 step 2) was moved to stage 6; see the decision log in `AGENTS.md` and open questions in `PROGRESS.md`.

## Stage 5 — Reader and image cache

**Goal:** pages can be read.

**Tasks:**

- [x] Load pages from the i1–i4 pool with fallback, decode `image`, convert RGBA → BGRA → `RenderImage`
- [x] Downscale large pages with `fast_image_resize` (2048 px width threshold)
- [x] Two-level cache: moka memory cache with own byte accounting plus disk cache in `cache_dir`, SHA-256 URL names and atomic writes
- [x] Vertical reader with native `gpui::list`/`ListState`, preload of three pages and `PageInfo.width/height` placeholders
- [x] Limit parallel loads with semaphore 4; abandon loads on exit through weak entity references
- [x] Tests: cache (5), loader (9 wiremock/URL tests) and reader (4: two placeholder tests and two headless `TestAppContext` tests for disk-cache rendering and network loading, including the `Compat` regression)
- [x] Create `stage-5` commit and tag, including `cargo build --release`

**Definition of done:** loading, decoding and the cache are covered by wiremock and cache round-trip tests. Headless UI tests cover page rendering and network loading. The mock-mode smoke test starts; manual reader navigation is optional (mock galleries have two pages). The general Definition of Done and release build pass.

**Dependencies:** stage 4

**Note:** live image loading was not checked because nhentai.net/CDN was unavailable from the development machine; coverage is provided by wiremock, `NH_RS_IMAGE_HOSTS` and mock mode.

## Stage 6 — Settings and core polish

**Goal:** the MVP core is complete.

**Tasks:**

- [x] Settings: change key, logout and theme
- [x] Lazy startup key validation (§6, step 2): background keyring read → Library for a found key (401/403 returns to onboarding), Onboarding for `NoEntry`, StorageChoice for an unavailable store (§6.2)
- [x] Dark and light themes from the specified palette
- [x] Error handling and UX polish, including 429 `Retry-After` retry
- [x] `docs/USER_GUIDE.md`
- [x] Create the commit and `stage-6` tag

**Definition of done:** settings work, themes switch and the general Definition of Done is satisfied.

**Dependencies:** stage 5

## Stage 7 — Tags, artists, groups and filters

**Goal:** navigate the catalog through tags and filters.

**Detailing:** split into 7a and 7b; each has its own commit/tag (`stage-7a`, `stage-7b`, then `stage-7`).

### Verified API basis

| Endpoint                  | Parameters                                                                                             | Response                                           | Limits                            |
| ------------------------- | ------------------------------------------------------------------------------------------------------ | -------------------------------------------------- | --------------------------------- |
| `GET /tags/{type}`        | `type` ∈ artist, category, character, group, language, parody, tag; sort, page, per_page (default 120) | `{result: Tag[], num_pages, per_page, total}`      | 15/min anonymous, 30/min with key |
| `GET /tags/{type}/{slug}` | —                                                                                                      | one `Tag`                                          | 15/min                            |
| `GET /tags/ids`           | `ids=1,2,…` up to 100                                                                                  | flat tag list                                      | 15/min                            |
| `POST /tags/search`       | body `{query, type, limit}` (about 24)                                                                 | flat autocomplete list                             | 30/min                            |
| `GET /galleries/tagged`   | numeric `tag_id`, sort, page, per_page ≤ 100                                                           | `Pagination<GalleryListItem>`, `total` may be null | 15/min anonymous                  |
| `GET /search`             | query, sort, page; always 25/page                                                                      | `Pagination<GalleryListItem>`                      | 10/min anonymous, 20/min with key |

The `Tag` model in `src/api/models.rs` matches live responses (`id`, `type`, `name`, `slug`, optional `url`, `count`, optional `description`). Search syntax verified by the reference client includes keywords, quoted exact phrases, `-word`, `-"phrase"`, `-artist:name`, `artist:name`, `language:english`, `tag:"big breasts"`, `pages:>10`, `favorites:>=100`, `uploaded:<7d` and `uploaded:>1m`.

### Substage 7a — tag lists and tag navigation

**Tasks:**

- [x] Add `list_tags` and `tagged_galleries` to `MangaApi`, mocks and wiremock tests; add `TagType` and nullable `total`
- [x] Tags screen with type tabs, name/count rows, substring filter and pagination
- [x] Click a tag to open galleries from `/galleries/tagged`, reusing `GalleryDelegate`/`ListState` in `LibraryView::tagged`
- [x] Clickable tags on Details
- [x] Tags button in the Library header and Tags → galleries → details navigation

**Definition of done:** artist, group and tag lists load; a tag opens its galleries; fmt/clippy/test/build/doc, `cargo tree -d` and Linux smoke pass.

**Stage 7 tasks:**

- [x] Detail the stage in `PLAN.md` before starting (filter format and related decisions), and agree it with the user.
- [x] Implement artist, group and tag lists (7a).
- [x] Implement user filters applied to all actions (7b).
- [x] Create the commit and `stage-7` tag.

**Stage definition of done:** filters and lists work; the general Definition of Done is satisfied.

**Dependencies:** stage 6

### Substage 7b — user filters applied to all actions

**Decision:** a saved `settings.toml` preset for language, excluded tag slugs and sort order applies to all actions.

**Tasks:**

- [x] `Settings.filters`: optional language, excluded tags and sort
- [x] Compile the preset into `/search`: `language:<lang>`, `-tag:<slug>` and the `sort` query parameter
- [x] Apply it everywhere: filtered catalog uses `/search`; search and tag lists receive preset sorting
- [x] Add the filter editor to Settings
- [x] Test query compilation, catalog routing, sort propagation and mocks

**Definition of done:** filters persist and apply to all lists; the general stage 7 Definition of Done is satisfied.

**Dependencies:** stage 6

## Stage 8 — Bookmarks and reading modes

**Goal:** extended reading.

**Detailing (§12, recorded in the decision log in §18 of `AGENTS.md`):** the decisions were made autonomously under the user's standing instruction to continue without pausing unless blocked, and follow directly from `AGENTS.md`:

1. **Favorites and history are local only.** Section 1 says that the application only reads content through the API and does not implement account actions such as service-side favorites. `src/store.rs` uses two JSON files in `ProjectDirs::data_dir()`: `bookmarks.json` (`{id, title, num_pages, added_at}`) and `history.json` (`{id, title, num_pages, last_page, updated_at}`, at most 100 records, newest first). Writes are atomic (temp + rename, as in `settings.rs`). A corrupt file becomes an empty list and emits `tracing::warn`; deserialization is lazy, as with settings. Time uses `SystemTime`, without a new dependency.
2. **Favorites/history UI.** `src/store.rs` is exposed through `SavedView` with Favorites and History modes, a scrollable list, rows containing title and page count, and history rows containing the last page and date. Clicking opens Details; bookmarks have Delete. Library has Favorites and History buttons in its header, routed through `AppView` to `Screen::Saved`. Details has a `☆ Add to favorites` / `★ In favorites` toggle and, when history exists, a separate `Continue from page N` button. Read still starts from page one.
3. **Reading history.** On leaving the reader through Back, Reader creates an entry with ID, title, page count and last page; AppView writes it to `history.json`.
4. **Page mode and RTL.** `settings.toml` stores `reader_mode = "continuous" | "page"` (default `continuous`) and `reader_rtl: bool` (default `false`). The Reader header has mode switches. Page mode shows one page, preloads the current page ±1 and has `‹ Back` / `Next ›` buttons. RTL reverses the button order in page mode. Direction does not change in vertical scrolling; this is documented in the user guide. Switches apply immediately and persist in `settings.toml`.
5. **Offline page cache.** Stage 5 already provides memory and disk cache, and the reader reads from disk. Details adds **Download for offline**. A background task with semaphore 4 runs every gallery page through `ImageLoader::load`, filling the memory and disk cache, and shows `Downloaded N/M` on the button. A page error is skipped and the final notification reports it. Afterward the reader works without a network connection through the disk cache. `DetailsView::new` receives `ImageLoaderHandle`.

The stage is split into substages, each with its own commit and tag (§12).

### Substage 8a — local storage, favorites and history

**Tasks:**

- [x] `src/store.rs`: bookmark/history entries, atomic load/save and history limit 100
- [x] `SavedView` with Favorite/History modes, Details navigation, removal, Library buttons and `Screen::Saved`
- [x] Details favorite toggle and **Resume from page N**
- [x] Reader history recording and opening at a requested page
- [x] JSON round trip, corrupt-file, history-limit and toggle tests

### Substage 8b — page mode, RTL and offline download

**Tasks:**

- [x] `reader_mode` and `reader_rtl` settings with serde tests
- [x] Single-page reader, navigation buttons, ±1 preload and immediate/saved mode controls
- [x] Details **Download for offline**, background preload of all pages and button progress
- [x] Page-mode rendering/navigation, preload-limit and settings tests

**Stage 8 tasks:**

- [x] Detail the stage in `PLAN.md` before starting and agree it.
- [x] Implement favorites/bookmarks and reading history (8a).
- [x] Implement page mode and RTL mode (8b).
- [x] Implement offline page cache (8b).
- [x] Create the commit and `stage-8` tag.

**Definition of done:** reading modes work and the general Definition of Done is satisfied.

**Dependencies:** stage 7

**Risks and questions:** the `sort` vocabulary and live responses were not checked because the network was unavailable; this does not block stage 8 because its features are local and cache-based.

## Stage 9 — Export and following

**Goal:** export and subscriptions.

**Decisions (2026-12-21, recorded in §18 of `AGENTS.md`):**

- The export format is **CBZ** (a ZIP of pages using `CompressionMethod::Stored`; images are already compressed and ZIP supplies the standard comic-reader wrapper). Torrents are not implemented because nhentai v2 has no torrent endpoint (§2.2).
- The dependency is `zip` 9.10.0 with `default-features = false`; Stored entries do not need compression features.
- Page bytes use the new `ImageLoader::load_raw` (disk → network, mirror rotation, semaphore 4), so export preserves source quality without decoding or downscaling. The extension comes from `PageInfo.path`.
- Archive names use `{sanitized title}-{id}.cbz`; the export directory is `ProjectDirs::download_dir()` (XDG Downloads / Windows Known Folders); writes are atomic (temp + rename in the same directory).
- Progress is per page (`Downloaded N/M…`); page errors are skipped and counted. The result is `Saved: {path}` or an error count.
- Batch export is a Library **Export page** button: all galleries on the current list page are processed sequentially (`id` → `GET /galleries/{id}` → CBZ), with `Gallery N/M` progress.
- Following is local in `data_dir/followed.json` (`tag_id`, `tag_type`, `name`). TagsView has Follow/Unfollow for artist and group tags. The Following screen opens a tag-mode Library through `GET /galleries/tagged`. The API has no push notification for new artist works, so checking is manual in the tag catalog; this limitation is documented in `docs/USER_GUIDE.md`.

The stage is split into substages, each with its own commit and tag (§12).

### Substage 9a — CBZ export

**Tasks:**

- [x] `ImageLoader::load_raw` with disk/network fallback, semaphore and mirror rotation
- [x] `src/export.rs`: atomic CBZ writes, filename sanitization and tests
- [x] Details **Save CBZ** with preload, progress and archive output
- [x] Library batch export of the current page
- [x] CBZ round trip, sanitization and raw-loader tests

### Substage 9b — following artists and groups

**Tasks:**

- [x] Atomic `followed.json` storage and tests
- [x] Follow/Unfollow controls in artist/group tag rows
- [x] Following screen and tag-mode navigation
- [x] Following button in Library and AppView navigation
- [x] Storage round trip, toggle and deduplication tests

**Stage 9 tasks:**

- [x] Detail the stage in `PLAN.md` before starting and agree it.
- [x] Implement export (archive or torrent) and batch export (9a).
- [x] Implement artist and group following (9b).
- [x] Create the commit and `stage-9` tag.

**Status:** the stage is complete (substage 9a and 9b).

**Definition of done:** export and following work and the general Definition of Done is satisfied.

**Dependencies:** stage 8

## Stage 10 — Release

**Goal:** release artifacts and current documentation, version `0.1.0`.

**Tasks:**

- [x] Linux AppImage/DEB/Flatpak and Windows MSI/NSIS/ZIP packaging; DEB, AppImage and ZIP were built, Flatpak was unavailable, and Windows instructions/NSIS were documented
- [x] Final documentation and README
- [x] Version `0.1.0` and `v0.1.0` tag
- [x] Commit and `stage-10` tag

**Definition of done:** artifacts can be built; the general Definition of Done and `cargo build --release` pass.

**Dependencies:** stage 9

## Version 1.0.0 — after stage 10

- [x] Update the application version and repository information.
- [x] Add About with version, icon links, GitHub Releases checking and an expandable current-version changelog.

## Version 1.1.0 — gallery-page improvements

**Goal:** make cover and page previews easier to use without opening the reader.

**Tasks:**

- [x] Double the gallery cover size.
- [x] Add 100×140 ↔ 200×280 page-preview size control.
- [x] Save the preview size in `settings.toml` for all galleries.
- [x] Open a full-size preview after holding the left button for 0.5 seconds and close it on release.
- [x] Update version and documentation to 1.1.0.

**Definition of done:** `cargo check` passes on Linux; the new gallery actions are documented in `docs/USER_GUIDE_EN.md` and the architecture decision in `docs/ARCHITECTURE_EN.md`.

**Dependencies:** version 1.0.0

## Version 1.2.0 — navigation, scale and download status

**Goal:** improve catalog navigation across displays and show background-download status.

**Tasks:**

- [x] Support mouse side buttons for back/forward navigation.
- [x] Duplicate catalog pagination at the bottom of the feed with page-number input.
- [x] Add persistent 100/125/150% interface scaling.
- [x] Add the current-section/download-progress row; later remove it after feedback because it consumed screen space.
- [x] Update version and documentation to 1.2.0.

**Definition of done:** Linux `cargo check` passes; the user guide, architecture, plan and changelog describe the behavior.

**Dependencies:** version 1.1.0

## Version 1.3.0 — export, tables and Linux installer

**Goal:** make local lists portable and improve tag/following navigation.

**Tasks:**

- [x] Export followed artists/groups and bookmarks to JSON.
- [x] Interactive Linux installer for a selected latest-release format.
- [x] Save tag-tab sorting by name/popularity.
- [x] Show all current-page tags in one table, up to five columns; show up to 30 following records per page.
- [x] Use available grid width and separate the sidebar button from the logo.
- [x] Add a follow button in an artist catalog.
- [x] Update version and documentation.

**Preparation Definition of done:** sources, checks and documentation match 1.3.0.

**Dependencies:** version 1.2.0

## Version 1.4.0 — account, updates and UX

**Goal:** connect supported account features to the nhentai API, add controllable animations, portable updates and Linux uninstall.

**Tasks:**

- [x] Synchronize account favorites through `/favorites` and `/galleries/{id}/favorite` with the API key; keep local bookmarks separate.
- [x] Show comments and open the nhentai comments section in the default browser.
- [x] Add Profile: read available `GET /user` fields and open nhentai settings for editing, avatar upload and password change.
- [x] Check, download and install marked portable ZIP/AppImage updates; system packages use their normal mechanisms.
- [x] Add smooth screen/sidebar transitions, an animation-disable setting and an accent-colored checkbox.
- [x] Add a Linux uninstaller for user-local AppImage, portable ZIP and Flatpak, with DEB delegated to APT and automatic shortcut discovery.
- [x] Add AppImage and portable ZIP shortcuts to the Linux installer.
- [x] Synchronize version, changelog, documentation and AppStream metadata.
- [x] Build and check final packages on target systems, then publish the release.

**Definition of done:** fmt, clippy, tests, build, rustdoc, wiremock coverage for new API operations, current instructions and a safely checked Linux installer.

**Dependencies:** version 1.3.0

## Version 1.5.0 — localization and documentation

**Goal:** add an English interface, language selection and English documentation files.

**Tasks:**

- [x] Add Russian, English and System language modes in Settings.
- [x] Detect the system locale and use English for unsupported locales.
- [x] Show translation coverage and note the AI-assisted translation in the changelog.
- [x] Translate every built-in interface string, including dynamic messages.
- [x] Create English copies next to the Russian documents.
- [x] Add README screenshot guidance and `CONTRIBUTING.md` for GitHub.
- [x] Synchronize application version and documentation to 1.5.0.

**Definition of done:** language changes immediately and persists; documentation and instructions are updated; the UI translation and documentation are explicitly marked AI-assisted.

**Decision:** read the system locale through `sys-locale`; choose Russian only for `ru`, English otherwise. Translate static keys through `ui::i18n`, and provide complete format strings for both languages through `tr_format!`. English documentation is marked AI-assisted.

## Version 1.5.1 — appearance themes

- [x] Add five themes from the [specification](THEMES.md) and persist the selection.
- [x] Add round accent and background previews and a reader page-tint toggle.
- [x] Prepare package metadata, documentation, changelog and screenshots.

## Version 1.5.2 — single-page reader fix

- [x] Fix the page area filling the available height in single-page mode.
- [x] Update the version, changelogs, README and release metadata.

## Version 1.6.0 — trending, gallery details, and connection settings

- [x] Add Trending now with service order, local filtering, and refresh.
- [x] Show groups, parodies and characters on separate rows in gallery details, with other tags listed below; retain the previous card layout.
- [x] Add system, direct, HTTP, HTTPS, and SOCKS5 with remote DNS, available before and after sign-in; passwords use system credential storage or the current session.
- [x] Read manual Linux system proxy settings from GSettings at startup and when reapplying the mode.
- [x] Organize Settings into six sections; show offline storage use and unapplied changes.
- [x] Highlight available page-turn areas in every theme in single-page mode, respecting RTL.
- [x] Bump the version and synchronize Russian and English documentation.

**Acceptance criteria:** verify trending order and filters, tag grouping, local proxies, settings persistence, and page-turn highlights in every theme. Platform verification is recorded in the [progress log](PROGRESS_EN.md).

## Version 1.7.0 — local web access

**Goal:** on explicit user request, run a LAN HTTP server on the PC with a responsive web UI, without including its dependencies in the ordinary build.

**Approved scope:** the web UI follows the app's theme and language and provides catalog, search, details, reading, local bookmarks and history, theme and language. Secrets and API-key changes are unavailable on the web; desktop performs API requests that need the key. Proxy passwords and other secret settings are not sent. The server runs only while explicitly enabled, and session data is in memory. HTTP on LAN is accepted with a clear warning about unencrypted traffic, short sessions and revocation.

**Tasks:**

- [x] Add `local-web` as an opt-in Cargo feature, disabled by default; make server and QR dependencies optional and guard module/UI with `#[cfg(feature = "local-web")]`.
- [x] Integrate web operations with existing API and local stores without copying or exposing the API key to the browser.
- [x] Implement explicit server start/stop and safe LAN address binding; check the TCP client's private IPv4 address against the selected interface subnet and disable CORS. If several interfaces qualify, wait for the user to choose.
- [x] Implement one-time pairing: 256-bit cryptographically random token, 2-minute lifetime, atomic one-time exchange for a session; place the token in the QR URL fragment, never log it, and remove it from the address bar before exchange.
- [x] Implement in-memory sessions: HttpOnly/SameSite=Strict cookie, 30 minutes idle, 8-hour maximum; revoke-all button invalidates every session and pairing token. Server stop revokes all.
- [x] Protect mutating routes with session, exact Host/Origin checks, CSRF token, expected methods and JSON Content-Type; disallow mutating GET and CORS.
- [x] Build a responsive frontend with shared theme and localization; show address, QR, countdown, session count, stop/revoke controls and warning about unencrypted LAN HTTP. Do not expose secrets or key-change operations.
- [x] Test pairing, session expiration and revocation, LAN restrictions, Host/Origin/CSRF, and the public settings schema without credentials.
- [x] Verify ordinary build without `local-web` and build with `--features local-web`; update Russian/English architecture, security and user guides, changelog, README, version metadata and plan/progress logs.
- [x] Check the Russian and English documentation against 1.7.0, verify desktop and web localization, and include both READMEs in portable ZIPs and Windows installers.
- [x] Prompt for the edition before the format in interactive install scripts (`local-web` by default), retain binary names and support uninstalling either edition on Linux.

**Definition of done:** feature is disabled by default and ordinary build excludes its optional dependencies; pairing is one-time and expires; revocation immediately closes all sessions; API key is absent from browser/logs/URLs; mutating requests are protected; access is LAN-restricted; tests and builds pass, with Linux/Windows results recorded.

**Dependencies:** version 1.6.0.

**Platform checks:** end-to-end flow verified on Linux with mocks. See the [progress log](PROGRESS_EN.md).

**User decisions:** web feature scope approved; transport is HTTP on LAN with UI warning, 30-minute idle / 8-hour maximum sessions and a revoke-all button.

## Version 1.8.0 — gallery links and system tray

- [x] **1.8a:** add icon buttons to copy gallery URLs and open them in the browser.
- [x] **1.8b:** implement the optional Windows and Linux tray, close to tray, restore the current screen, and login startup. Show menu icons where supported.
- [x] **1.8c:** quit, confirm sign-out and key removal, clear the temporary cache, open update settings from a notification, and manage local access with QR display in the desktop app or browser.
- [x] **1.8d:** sync metadata and bilingual documentation, check both editions, and record the Linux and Windows results.
- [x] **1.8e:** add monochrome tray icons, a saved default IPv4 address for `local-web`, a themed browser QR page, and compact gallery buttons.

**Platform checks:** Linux testing and Windows cross-checks; see the [progress log](PROGRESS_EN.md) for coverage and limitations.

## Version 1.8.1 — security review and optimization

- [x] 0. Record build timings, binary sizes and dependency trees for both editions. Distinguish native checks from cross-checks.
- [x] 1. [Report on safeguards and dependency checks (Russian)](AUDIT-1.8.1.md). Wait for user approval.
- [x] 2a. Update both active `zbus` branches within their major versions.
- [x] 2b. Confirm logout from settings after key removal and allow retry.
- [x] 2c. Measure typical sizes and limit response reads and page processing.
- [x] 2d. Check unused code and dependencies on both platforms and evaluate a `chrono` replacement with tests.
- [x] 3a. Compare duplicate versions and features on Linux and Windows for both editions. Review direct `http` and `async-compat` use, `image` formats and pixel processing. Measure each change.
- [x] 3b. [Evaluate a `reqwest` upgrade separately](AUDIT-1.8.1.md#отдельное-предложение-по-reqwest) (Russian): TLS, root certificates, proxies and duplicates. Keep the current version pending approval.
- [x] 4. [Measure loading, decoding, resizing, scrolling, reader and Moka memory, UI thread work and request cancellation](AUDIT-1.8.1.md#4-профилирование-ридера) (Russian). Repeat measurements after changes and retain only verified improvements.
- [x] 5. [Compare dev and release profiles, linking and caching](AUDIT-1.8.1.md#5-сборка-и-проверка-приложения) (Russian). Measure page processing and check application workflows, `local-web` and both DEB packages.
- [x] 5a. Switch both editions to `fat / 3`, [retest Linux builds and packages](AUDIT-1.8.1.md#проверки-после-перехода-на-полный-lto), document optional `target-cpu=native`.
- [x] 5b. [Review dependency licenses](AUDIT-1.8.1.md#проверка-лицензий) and add `deny.toml`.
- [x] 5c. Prepare [instructions](AUDIT-WINDOWS-1.8.1.md) and a [script](../packaging/windows/audit-1.8.1.ps1) for the native Windows review.
- [x] 5d. Complete the [native Windows review](AUDIT-1.8.1.md#нативная-проверка-windows) (Russian).
  - [x] Check both MSVC builds, investigate rustdoc errors and profile-dependent sidebar tests, verify logs, executables and dependency graphs.
  - [x] Exercise the mock desktop UI, D3D11, tray, reader, history and CBZ export in both editions.
  - [x] The user checked Credential Manager, storage failure, autostart, the system proxy and tray icon placement.
  - [x] The user completed the `local-web` network workflow with QR pairing and a browser.
  - [x] The user checked ZIP, NSIS, MSI and the installation lifecycle.
- [x] Complete the [final Linux checks](AUDIT-LINUX-1.8.1.md) after `4120c1b` and `cdcbafb`. Verify the approved D-Bus update in both editions, including the sidebar, offline library and repeated tests. [Results](AUDIT-1.8.1.md#финальная-проверка-linux) (Russian).

### Separate task — migrate from Chrono to Jiff

- [x] Approved: hide dates outside Jiff’s range and use UTC with an explicit `UTC+00:00` when the system time zone is unavailable.
- [x] Migrate publication and comment times to Jiff 1.x. Preserve Unix seconds, `%Y-%m-%d %H:%M:%S (UTC%:z)` and reading history.
- [x] Bring the [compatibility cases](check-publication-time.rs) into application tests: five time zones, RU/EN, DST transitions, fractional offsets, epoch boundaries, 2038, 2100, year 10000 and `i64` extremes. Check both edge cases and the system zone on Linux.
- [x] Remove `chrono`, review both dependency trees and advisories, run checks and compare release sizes. Update documentation and release notes.
- [x] Check the native Windows system zone: both executables showed the expected Gallery 7 time in Russian and English (`UTC+04:00`).

## Version 1.8.2 — high refresh rates and first launch

**Goal:** keep the interface smooth on high refresh rate displays and improve the first launch screen.

**Tasks:**

- [x] Check high refresh rate rendering: the user confirmed more than 60 frames per second. Review GPUI sources for Linux X11/Wayland and Windows; do not add a fixed 60 FPS cap or continuous redraw loop, and leave presentation synchronization to the platform stack. The user did not specify the OS used for the check.
- [x] Show `assets/logo.png` on the first launch screen. Keep it clear at different UI scales and themes, without crowding the onboarding fields or actions.
- [x] Add a visible language switch button to the first launch screen, before API-key entry. Apply changes immediately and persist them in `settings.toml`, using the same setting as the main settings screen.
- [x] Detect the system locale on first launch. If the app includes a translation for it and it differs from the current screen language, offer to switch; the offer must not block key entry. Keep the existing fallback behavior (English) for unsupported locales.
- [x] Update the RU/EN user guides, architecture, changelog, version metadata and plan/progress logs. Describe high refresh rate support without promising a specific rate when it depends on the windowing stack or display.

## Version 1.8.3 — reader and API limits

**Goal:** make reader navigation predictable and subscription refresh resilient to API limits.

**Tasks:**

- [x] From the last page, forward navigation returns to gallery details in the desktop and phone browser readers.
- [x] Check live `/search` responses, document that the exact server quota is unknown, and show the client limit and request counter before the latest 429 in Account settings.
- [x] Use the account API key for filtered subscription searches when available; pause between pages, wait after 429 and retry the interrupted page up to three times. Add a cancel action.
- [x] Install Linux runtime dependencies for DEB/ZIP on Debian, Ubuntu and Arch-based systems; check package manager flows in containers.
- [x] Update the RU/EN user and API guides, release notes, changelogs, READMEs, BUILD guides, AppStream and plan/progress logs.
- [ ] The user will build and publish; verify release metadata and artifact contents before that step.

**Live API results:** see [API_EN.md](API_EN.md#errors-and-limits); one run cannot establish the server quota.

## Version 1.9.0 — macOS beta (core scope)

**Goal:** add macOS 12+ (aarch64/x86_64) as the third target OS with the core beta scope (key, catalog, details, reader, settings). The detailed plan and stage journal live in [plan.md](plan.md) (M0–M5).

**Tasks:**

- [x] M0: spike — dependencies compile for the darwin targets; verification through CI (GitHub Actions, native macOS runners).
- [x] M1: platform gating — tray/autostart/portable updates are no-ops, settings items hidden; `keyring` `apple-native`.
- [x] M2: key and onboarding — Keychain; macOS storage-error wording (+EN).
- [x] M3: proxy and paths — `reqwest` `system-proxy`; macOS branch in connection settings; `directories` paths.
- [x] M4: packaging — `packaging/build-macos.sh`: universal `.app` + `.dmg`; CI `package` job.
- [x] M5: RU/EN documentation, version 1.9.0, full check run.
- [ ] The user will build and publish; verify release metadata and artifact contents before that step.

**Verification:** all commands green on Linux; docs do not contradict the code; darwin builds — CI after the push.

## Faster repeated builds

**Stage 1 of 1 — approved.** Reuse compatible Cargo artifacts across editions and package formats. Preserve Docker and Flatpak caches.

**Verification.** Build both editions, repeat the first and check Cargo's `Fresh` status. Check ZIP contents and repeat Flatpak packaging with unchanged and modified sources. Run tests, Clippy and a development build.
