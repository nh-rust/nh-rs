# Changelog

[Русская версия](CHANGELOG.md)

> English translation of [CHANGELOG.md](CHANGELOG.md). This document is AI-assisted and may contain errors.

All notable project changes are documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Preparations for macOS support (beta, core scope): the project compiles
  for the macOS target (aarch64/x86_64), and a CI skeleton for verifying
  macOS builds has been added.
- macOS: the API key is entered on the first-launch screen and stored in the
  system store (Keychain); when the store is unavailable, **Retry** and
  **Don't save** are offered.
- macOS: the **System proxy** mode uses the system proxy settings
  (HTTP/HTTPS); PAC and automatic discovery are not supported.
- macOS: CI builds a universal `.app` in a `.dmg` (arm64+x86_64, ad-hoc
  signing) — the **macOS** workflow, packaging job.

### Changed

- macOS: platform-unavailable features are disabled — the system tray,
  autostart, and portable updates behave as no-ops, and the corresponding
  settings items are hidden.

## [1.8.3] - 2026-12-30

### Added

- Account settings show the client request limit and the request count before the latest 429; API measurements are documented separately.

### Changed

- Turning forward from the last page returns to the gallery in the desktop reader and the browser reader on phones.
- Following checks pause between pages, wait after a 429 and retry the interrupted page. Filtered subscription searches use the account API key when available.
- The Linux installer installs runtime libraries for DEB and ZIP on Debian/Ubuntu and Arch Linux derivatives.

## [1.8.2] - 2026-12-30

### Added

- The reader and interface are not capped at 60 FPS; while scrolling, rendering follows the display and graphics stack capabilities.
- The first launch screen shows the nh-rs logo and a button to switch between Russian and English. The choice applies immediately and is saved in settings.
- If the selected language differs from the system language and the app includes its translation, the first launch screen offers to switch. The offer does not block API key entry.

## [1.8.1] - 2026-12-30

- On Linux, updated zbus and zvariant to prevent malformed D-Bus messages from interrupting the connection or consuming excessive memory.
- Logging out from settings now waits for key removal and offers a retry if it fails.
- Network responses and image sizes are bounded. The reader checks page dimensions and memory needs before converting pixels.
- Publication and comment times now use Jiff. If the computer's time zone is unavailable, times appear in UTC. Dates outside the supported range are hidden.
- The cache releases its image references immediately on eviction and clearing.
- The reader releases distant pages and cancels obsolete loads when navigating or closing.
- Debug builds decode and resize pages faster.
- Release builds use full LTO to reduce executable size.

## [1.8.0] - 2026-12-29

### Added

- Gallery details have icon buttons for copying the gallery link or opening it on nhentai in the default browser.
- Interface settings can enable the system tray, close to tray, and start nh-rs at sign-in. Reopening the window restores the current screen.
- The tray menu can clear the temporary cache, check for updates, sign out after confirmation, or quit the app. An update notification opens the About section.
- The `local-web` edition can toggle local access from the tray, copy the one-time link, and show its QR code inside nh-rs or in the PC's browser.
- The `local-web` edition can save a default network address for starts from Settings or the tray. The address is retained across restarts. You can reset it or choose another address for one start. If the saved address is unavailable, the app asks you to choose a network manually.

### Changed

- Tray menu items use monochrome icons with contrast on light and dark backgrounds.
- The QR page opened from the tray shows a centered card with the nh-rs logo in the app's selected theme.
- Gallery action buttons have icons. In narrow windows, labels move into tooltips and return when the window widens.

## [1.7.0] - 2026-12-28

### Added

- Builds with `local-web` have a Local access section with a responsive mobile interface for catalog, search, gallery details, reading and shared bookmarks, history, theme and language. Ordinary builds exclude the module.
- Pair with a one-time link or QR code valid for two minutes. The HTTP server is reachable only on the selected private IPv4 subnet; Settings warn about unencrypted traffic and let you revoke all sessions in one action.
- Browser writes require an authorized session and CSRF protection. The API key and proxy password stay on the PC.
- Web gallery pages automatically load nhentai comments with pagination below the gallery details.
- The Linux and Windows release scripts build both the standard and `local-web` editions. On the About page, you can switch to the edition with local access.

### Changed

- The Linux and Windows install scripts ask for an edition before the format; Enter selects `local-web`. Installed filenames stay the same. When both user Flatpak branches are installed, the uninstall script lets you choose which one to remove.
- In-app updates keep the installed edition and support standalone release BIN/EXE files. Older builds without the web server update to the standard edition. Local access is visible but disabled in standard-edition Settings.
- The web catalog, search, bookmarks and history show at most two cards per row. Cards mirror the desktop catalog with uncropped covers, titles, artists, page counts and a heart for shared bookmarks.
- The web header includes the app logo. Gallery details show the cover below the title and collapsible page previews. If a card thumbnail fails to load, the app tries the cover or first page.
- The browser tab shows the nh-rs icon and mirrors the desktop title format: the current section, gallery title or “Page N of M.”
- The web reader puts its mode switch, page number and jump control in a bottom bar. In single-page mode, tapping either edge turns pages and respects RTL.
- Page turns and jumps align the top of the image just below the header. Return links span the content width, and gallery details use even padding.
- The cover on a gallery's details page matches the width of the panel below it. Tapping it opens the reader at page 1.
- Pages fill the full screen width without cropping in both web reader modes.
- The web Appearance section is now Settings and includes a reader mode selector. The browser remembers the choice.
- Reading focus uses a black AMOLED palette and muted white text in both readers, regardless of the selected theme. The image and reading position stay unchanged.
- Web gallery details put local bookmarks, nhentai favorites and previews in one toolbar. The preview button fills the remaining width. The desktop buttons use the sidebar icons. Both versions show category and language separately and use the same tag order.
- Changing the language refreshes the open web screen and preserves the current reader page and search draft. The disabled Local access entry is translated in the standard edition too. ZIP archives and Windows installers include the English README.

## [1.6.0] - 2026-12-28

### Added

- **Trending now** in the sidebar: refresh and filter the service's selection while preserving its order.
- **Follow** in a group's catalog, including exact-name searches with `group:`.
- Connection settings on first launch and in the app: system proxy, direct connection, HTTP, HTTPS, and SOCKS5 with remote DNS. Test API access and apply settings without restarting. Save the password in the system credential store or keep it for the session only.
- In single-page mode, available page-turn areas are marked with arrows and highlighted in every theme. The highlight grows stronger on hover, and RTL swaps the page-turn sides.

### Changed

- The **← Back** button stays in the same position across section headers, with headings and action buttons centered alongside it. **Following** and **Tags** use the same heading style as the other sections. The logo aligns with section icons in the expanded sidebar.
- On Linux, **System proxy** reads the manual proxy configuration and bypass list from GSettings when no proxy address is set in the environment.
- Gallery details show groups, parodies, and characters on separate rows directly beneath the artists, followed by the remaining tags. Select a tag to browse its galleries.
- Settings are organized into six sections. Storage shows how much space offline copies use, and the filter and proxy editors indicate unapplied changes.

## [1.5.2] - 2026-12-27

### Fixed

- In single-page mode, the page image now fills the available window height while preserving its aspect ratio.

## [1.5.1] - 2026-12-27

### Added

- Added AMOLED, Sepia, Midnight, Sakura and Matcha themes; selection applies immediately and is saved.
- Added a reader page-tint toggle in settings.
- Theme buttons show a round preview of the theme's accent and background colors; the README includes screenshots of all five new themes.

## [1.5.0] - 2026-12-27

### Added

- The entire built-in interface is translated into English, including tooltips, errors, dialogs and operation statuses. Settings shows translation coverage: **100%**.
- The language can be changed in Settings without restarting. The app uses the system language by default and falls back to English for unsupported locales.
- English documentation files were added alongside the Russian documents (`*_EN.md`).
- Contribution guides are available in [Russian](CONTRIBUTING.md) and [English](CONTRIBUTING_EN.md), covering development, translation, bug reports and pull requests.
- The README now has an expandable screenshot section listing allowed materials.

### Translation note

- The English UI and documentation were prepared with AI assistance. They may contain inaccuracies or errors; corrections are welcome through an issue or pull request.

## [1.4.0] - 2026-12-27

### Added

- The Linux installer creates application-menu shortcuts for AppImage and portable ZIP.
- Added a Linux uninstaller for AppImage, portable ZIP, Flatpak and DEB. For the selected installation, it finds and removes matching shortcuts from the user's application menu and desktop.
- Added smooth screen transitions and animated sidebar resizing, with a setting to disable animations immediately and on future launches.
- Added a separate **nhentai Favorites** section synchronized through the API key. Local bookmarks remain in **Bookmarks**.
- Added comment reading, author cards and a separate **Profile** section with avatar, name, description, favorite tags and a refresh button.
- **Write a comment** opens the gallery's comments section in the default browser.
- Built-in updates for AppImage and marked portable ZIP files verify the release file size and SHA-256. System packages provide a release link instead.

### Fixed

- The animation checkbox uses the active theme's accent color and remains readable in both light and dark themes.
- Removed the email row from **Profile**. If the account has no avatar, nh-rs displays its own icon; the public profile link uses `/users/{id}/{slug}`.
- **Edit profile on nhentai** opens the official settings, where users can upload an avatar, edit profile fields and change their password. An API key does not provide access to the email address.

## [1.3.0] - 2026-12-26

### Added

- Export bookmarks and followed artists/groups to JSON through the system folder picker.
- Interactive Linux installer for the latest GitHub release in DEB, AppImage, ZIP and Flatpak formats.
- Per-tab tag sorting by name or popularity, with the selection saved.
- Import previously exported bookmarks and followed items, merging without duplicates.
- **Follow / Unfollow** button beside the artist catalog heading.
- Following pagination with up to 30 entries per page.
- Full gallery-title tooltip on cards and in the reader header.
- Gallery publication date and time in the computer's local time zone.

### Changed

- All tags on the current page appear in one scrollable table, with no artificial row limit.
- Cards with multiple artists show the first name and the count of remaining artists; hovering reveals the full list.

### Fixed

- Catalog, saved-item, tag, following and preview grids use the available width after accounting for the sidebar and UI scale. Tags and following use up to five columns. Short tag lists no longer stretch vertically.
- The sidebar toggle is separate from the logo: beside it in the full sidebar and below it in the compact sidebar. Clicking the logo opens the home page.
- Controls wrap on narrow windows, and gallery cover and description stack vertically.
- In the **Artists** and **Groups** tabs, the follow button stays on the same line as the name and count.
- Catalog cards load author names from gallery details when the list response lacks tags. Old bookmarks and history entries also resolve missing author names from details.

## [1.2.0] - 2026-12-26

### Added

- Mouse side buttons navigate backward and forward through screen history.
- Added centered bottom-of-catalog pagination with a page-number field and Enter navigation.
- Added 100%, 125% and 150% interface scaling in Settings; the choice is saved in `settings.toml`.
- Linux desktop entry, window app ID and icon name now use one application ID.

### Fixed

- The system window title again shows the current section and, in the reader, the current page number. It updates on navigation and scrolling.
- Changing between 100/125/150% immediately resizes text, buttons, fields and the catalog grid. The selected scale survives theme changes.
- The catalog's bottom pagination field keeps the entered page number until Enter; navigation loads that page.
- The bottom pagination field loses focus after Enter or a click outside it.
- Search, filter, tag and API-key fields also hide the cursor and outline after Enter or an outside click.

## [1.1.0] - 2026-12-25

### Added

- On a gallery page, holding the left mouse button on a page preview for 0.5 seconds opens a full-size overlay. It closes when the button is released; a short click still opens that page in the reader.
- Added a page-preview grid size control. The choice is saved in `settings.toml` and applies to other galleries.

### Changed

- Doubled the gallery-page cover size.

### Fixed

- Added `packaging/windows/build.bat`, which automatically loads the x64 Visual Studio environment and checks for `link.exe` before starting the build.

## [1.0.0] - 2026-12-21

### Added

- Added **About** at the bottom of Settings, with version, GitHub and Telegram links, update check and changelog.
- The **Offline** section can read downloaded works without a network connection. Settings can clear the image cache and offline copies separately.
- Following remembers filters and displays a new-work count after **Refresh**.
- Author names on cards and details open the catalog for that author.
- Gallery details can open a page from its preview; the reader can turn pages by clicking window edges, respecting RTL.

### Changed

- The Shelf sidebar adapts to the window and can resume reading. **Back** returns to the previous section.
- The catalog shows up to 25 covered galleries, remembers grid density, and can sort the current page and toggle favorites.
- Search runs one second after typing or immediately on Enter. Added a page-count filter. Tag search covers the full index.
- Favorites and history use grids. History keeps up to 100 works.
- CBZ export starts from gallery details. Select a folder once and save later archives without another path prompt.

### Fixed

- During API-key validation, network and service-limit errors are no longer reported as a rejected key. Whitespace around the key is trimmed.
- The reader uses the available window height and preserves position when returning home.
- Confirmation dialogs use the selected theme and wrap long text. Tag tabs have improved contrast.
- The catalog displays loading and empty-result states. Settings show a save confirmation.
- Windows: the app starts without a console, with an `nh-rs` title and an embedded icon.
- The MSI installer has a Russian-language wizard, adds a Start-menu shortcut and replaces an earlier package version.
- On startup, the interface selects installed fonts without probing an unavailable font family.
- AppImage and Flatpak include AppStream metadata; the AppImage also receives an explicit application entry.
- Docker and Flatpak build scripts pass the root `build.rs` along with the sources.

## [0.1.0] - 2026-12-21

### Added

- Project skeleton: `Cargo.toml` (package `nh-rs`), `.gitignore` and `src/main.rs` skeleton.
- Tracking documents: `PLAN.md`, `PROGRESS.md` and `CHANGELOG.md`.
- Documentation skeletons under `docs/`: architecture, API, security and development.
- `README.md` with project description and development status.
- GPUI spike window with masked input and a button (stage 1); pinned working versions of `gpui` 0.3.0, `gpui_platform` 0.3.0 and `gpui-component` 1.0.0.
- Onboarding (stage 2): masked API-key input, `GET /user/profile` validation, storage in the system keyring or a passphrase-encrypted file (Linux), session-only mode, and storage choice when Secret Service is unavailable (§6.2), saved in `settings.toml`.
- Gallery catalog (stage 3): Library list, title search and pagination (25 per page, as in the API); Details with gallery pages; navigation Onboarding → Library → Details → Library. Uses `MockMangaApi`; live API integration was stage 4.
- Real nhentai v2 API (stage 4): `NhentaiClient` (reqwest + rustls) implements `MangaApi` for key validation, `GET /galleries`, `GET /search`, `GET /galleries/{id}`, popular and random. Includes a 120 requests / 60 seconds token bucket, 429 + `Retry-After` handling and user-facing errors. Models follow recorded live responses and tolerate additional fields. Library and Details use the trait with server pagination and debounced search; `NH_RS_MOCK_API=1` selects the mock, and `NH_RS_API_BASE_URL` overrides the base URL.
- Reader and image cache (stage 5): Reader uses virtualized vertical `gpui::list`, page-height placeholders and preloads the next three pages. `images::ImageLoader` rotates mirrors `i1`–`i4` on 5xx, limits concurrency to four, decodes with `image` and downsizes large pages. Two-level cache: moka memory cache capped at 256 MiB by bytes, and disk cache under `cache_dir` with SHA-256 URL filenames and atomic writes. Override mirrors with `NH_RS_IMAGE_HOSTS`.
- Settings and core polish (stage 6): dark/light themes, change-key and logout actions; keyring startup loading on the background executor; lazy 401/403 validation returning to onboarding; onboarding notices; one automatic retry after 429 when `Retry-After` is at most five seconds; theme changes without recreating screens; `docs/USER_GUIDE.md`.
- Tags and navigation (stage 7a): **Tags** screen using `GET /tags/{type}` with tabs for tags, artists, groups, parodies, characters, categories and languages; server pagination and local substring filtering. Clicking a tag opens its galleries through `GET /galleries/tagged`. Tag endpoints are public; 401/403 still trigger lazy key validation.
- User filters (stage 7b): a `settings.toml` preset for language, excluded tag slugs and sort order, applied to all catalog actions. Language and exclusions compile into `/search` (`language:<language> -tag:<slugs>`); filtered catalog uses `/search`, otherwise `GET /galleries`; user search is combined with the preset; sort is passed to `/search` and `/galleries/tagged`. Saving filters immediately refreshes the catalog.
- Local favorites and reading history (stage 8a): atomic JSON storage in `data_dir/bookmarks.json` and `history.json`; corrupt files become empty lists. Saved-items screen, gallery bookmark toggle, **Resume from page N**, history updates on reader exit and a 100-entry history limit. These records are local and are not synchronized to the service.
- Reading modes and offline cache (stage 8b): single-page mode with previous/next buttons and current-page ±1 preload, alongside continuous scrolling. Reader mode and RTL switches save to `settings.toml`; RTL reverses single-page controls. **Download for offline** loads all gallery pages into cache and shows progress; page errors are summarized at the end.
- CBZ export (stage 9a): gallery Details saves a ZIP of original page bytes to the user's downloads folder (XDG Downloads on Linux, Known Folders on Windows); Library can batch-export every gallery on the current catalog page. Uses `ImageLoader::load_raw`, stored ZIP entries and atomic writes. Filenames are Windows-safe; failed pages are counted. The API has no torrent endpoint.
- Following artists and groups (stage 9b): **Tags** can follow artist/group tags, saved in `data_dir/followed.json`; the Following screen opens galleries for the tag via `GET /galleries/tagged`. There is no push notification endpoint for new author works, so checks are manual.
- Release builds and artifacts (stage 10): Cargo release profile (`lto = "thin"`, `codegen-units = 1`, `strip = true`), app icon and desktop file; DEB, AppImage and portable ZIP instructions/scripts. The Windows NSIS script is `packaging/windows/nh-rs.nsis`.
