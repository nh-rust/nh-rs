# Progress

[Русская версия](PROGRESS.md)

**Current source version:** 1.9.0 (macOS beta prepared; the user will build and publish)
**Updated:** 2026-12-31

| Stage | Name                                     | Status | Tag                               | Date       |
| ----- | ---------------------------------------- | ------ | --------------------------------- | ---------- |
| 0     | Bootstrap                                | ✅      | `stage-0`                         | 2026-12-21 |
| 1     | Spike                                    | ✅      | `stage-1`                         | 2026-12-21 |
| 2     | Secrets and onboarding                   | ✅      | `stage-2`                         | 2026-12-21 |
| 3     | Mock application skeleton                | ✅      | `stage-3`                         | 2026-12-21 |
| 4     | Real API                                 | ✅      | `stage-4`                         | 2026-12-21 |
| 5     | Reader and image cache                   | ✅      | `stage-5`                         | 2026-12-21 |
| 6     | Settings and core polish                 | ✅      | `stage-6`                         | 2026-12-21 |
| 7     | Tags, artists, groups and filters        | ✅      | `stage-7a`, `stage-7b`, `stage-7` | 2026-12-21 |
| 8     | Bookmarks and reading modes              | ✅      | `stage-8a`, `stage-8b`, `stage-8` | 2026-12-21 |
| 9     | Export and following                     | ✅      | `stage-9a`, `stage-9b`, `stage-9` | 2026-12-21 |
| 10    | Release                                  | ✅      | `stage-10`, `v0.1.0`              | 2026-12-21 |
| 1.0.0 | About and update checks                  | ✅      | `v1.0.0`                          | 2026-12-21 |
| 1.1.0 | Gallery page improvements                | ✅      | `v1.1.0`                          | 2026-12-25 |
| 1.2.0 | Navigation, scaling, and downloads       | ✅      | `v1.2.0`                          | 2026-12-26 |
| 1.3.0 | Export, tables, and Linux installer      | ✅      | `v1.3.0`                          | 2026-12-26 |
| 1.4.0 | Account, updates, and interface          | ✅      | `v1.4.0`                          | 2026-12-27 |
| 1.5.0 | Localization and documentation           | ✅      | `v1.5.0`                          | 2026-12-27 |
| 1.5.1 | Appearance themes                        | ✅      | `v1.5.1`                          | 2026-12-27 |
| 1.5.2 | Single-page mode fix                     | ✅      | `v1.5.2`                          | 2026-12-27 |
| 1.6.0 | Trending, galleries, reader, and proxies | ✅      | `v1.6.0`                          | 2026-12-28 |
| 1.7.0 | Local web access                         | ✅      | `v1.7.0`                          | 2026-12-28 |
| 1.8.0 | Gallery links and system tray            | ✅      | `v1.8.0`                          | 2026-12-29 |
| 1.8.1 | Security review and optimization         | ✅      | `v1.8.1`                          | 2026-12-30 |
| 1.8.2 | High refresh rates and first launch      | ✅      | `v1.8.2`                          | 2026-12-30 |
| 1.8.3 | Reader and API limits                    | 🟡      | —                                 | —          |
| 1.9.0 | macOS beta (core)                        | 🟡      | —                                 | —          |

Statuses: ⬜ not started · 🟡 in progress · ✅ complete · ⛔ blocked

### Version 1.9.0 — macOS beta (core scope)

- macOS 12+ (aarch64/x86_64) is the third target OS; the beta scope is the core (key, catalog, details, reader, settings). The full plan and journal live in [plan.md](plan.md).
- CI: the **macOS** workflow (`check` for both darwin targets plus the `package` job — a universal `.app` in a `.dmg` via `packaging/build-macos.sh`, the `nh-rs-macos-universal` artifact, 30-day retention).
- Platform gating: tray/autostart/portable updates are no-op `platform` modules, `tray_available()` is false and their settings items are hidden; the remaining features (bookmarks, history, following, CBZ, local-web) stay in the binary unhidden.
- Key: Keychain (`keyring` `apple-native`); the storage-error wording got a macOS branch (+EN); sign-out removes the Keychain entry.
- Proxy: the `system-proxy` feature in the macOS Cargo section — `Route::System` reads the system HTTP/HTTPS proxy (SCDynamicStore); the connection settings got a macOS text branch (+EN). PAC and automatic discovery are unsupported.
- Checks: Linux fmt/clippy/test/build/doc/`cargo tree -d` are green; darwin builds run only in CI (native runners) and are verified after the push.


- Turning forward from the last page returns to gallery details in the desktop and browser readers.
- Following waits after a 429, retries the interrupted page up to three times, and uses the account key for filtered searches when available. A check can be cancelled.
- Account settings show the client limit of 120 requests per 60 seconds and the request counter before the latest 429. API measurements are documented in the API guide.
- The Linux installer installs runtime libraries for DEB and ZIP on Debian/Ubuntu and Arch Linux derivatives.
- Documentation now records anonymous and authenticated search measurements, retry behavior, and Linux runtime dependencies. RU/EN release notes are ready. The user will build, tag and push the release.

### Version 1.8.2 — high refresh rates and first launch

- The user checked a high refresh rate display and confirmed rendering above 60 FPS. GPUI 0.3 has no application-wide 60 FPS cap. WGPU uses FIFO on X11 and Mailbox on Wayland; Windows waits for DWM VSync and uses a 60 Hz fallback only when the OS does not return an interval. Wayland and Windows report the display interval; X11 does not.
- Onboarding now has the logo, immediate RU/EN switching with persistence, and a non-blocking offer to use a supported system language when it differs from the saved choice.
- Updated the plan, guides, architecture, changelog, README, BUILD and AppStream in RU/EN. `cargo fmt --check` and `git diff --check` passed; `cargo check --all-targets` passed earlier.

### Version 1.8.1 — security review and optimization (2026-12-29)

- **December 30, 2026.** The stable 1.8.1 release date is recorded in both changelogs and AppStream. The maintainer will build the packages. [Release notes](RELEASE-1.8.1_EN.md) · [Publication checklist](../BUILD_EN.md#publishing-on-github)

- **2026-12-30, [Linux review complete](AUDIT-1.8.1.md#финальная-проверка-linux) (Russian).** Applied the four Windows commits through `eb4c0ed` by fast-forward. With user approval, `5811c33` updated `zbus` to 5.19.2 and 6.10.0 and `zvariant` to 5.15.2. The Windows GNU and MSVC graphs are unchanged. All four full `deny` runs passed. `cargo audit` exited 1 only for inactive `zbus 4.4.0`. Nine maintenance warnings remain, six in active Linux graphs.

- **Native Linux.** Both editions passed formatting, check, Clippy, rustdoc, dev and release builds and three full test runs each (198 / 205). The GUI restored the sidebar thumbnail, resumed on page 2 and reopened the offline copy with the image server stopped and cache set aside. D-Bus tray checks passed. The audit is complete. Publication requires separate approval.

- **2026-12-30:** rebuilt both MSVC release executables at `cdcbafb` (35,822,592 / 37,552,640 bytes). Verified hashes, shaders and icons. Checked sign-in, catalog, resume on page 2, return to details and quit from the tray in both dev and release builds.

- **5d, [native Windows](AUDIT-1.8.1.md#нативная-проверка-windows) (Russian).** Checked both `5cb5c12` MSVC release builds, shaders, icons, D3D11, mock sign-in, catalog, search, tags, favorites, bookmarks, reader, history, CBZ, RU/EN timestamps, scaling, themes and tray. Fixed rustdoc links in `4120c1b` and isolated sidebar tests from the user profile in `cdcbafb`. Formatting, check, Clippy, rustdoc, dev, `tree -d` and four test runs per edition passed (188 / 195). One earlier abnormal test process exit remains unexplained.

- **Dependencies:** all four full `cargo deny` checks passed. `cargo audit` returned 1 for inactive `zbus 4.4.0`, with nine maintenance warnings. The Linux review below the Windows section of the report covers the preliminary RustSec entries.

- **2026-12-30, Windows review complete.** The user confirmed completing the remaining checks: Credential Manager and storage failure, autostart, system proxy, tray icon placement, the `local-web` network workflow, ZIP, NSIS and MSI.

- [`fat / 3` verification](AUDIT-1.8.1.md#проверки-после-перехода-на-полный-lto): Linux fmt, check, Clippy, 198 / 205 tests, rustdoc, dev, release, isolated HTTP, mock UI and both DEB install and removal checks passed. Release executables shrank by 8.14 / 8.13%, DEBs by 2.97 / 3.07%. Verified the [personal CPU build](../BUILD_EN.md#building-for-a-specific-cpu) on Linux. Windows GNU check and Clippy passed.

- [Step 5](AUDIT-1.8.1.md#5-сборка-и-проверка-приложения) (Russian): optimized eight crates in dev/test. Time to create a `RenderImage` fell by 42–68% across five synthetic pages. Linux: 198 / 205 tests, both release builds, mock UI workflows, HTTP on an isolated network, installation and removal of both DEBs on Debian 13. Windows GNU: dev check and Clippy. Native Windows and Windows release builds remain untested.

- The user chose to wait for upstream font library updates. The `skrifa` prototype patches remain outside the project.

- Review steps 0–5 are complete. The `thin / 3` and `fat / 3` comparison in `ce468bb` found 8.1% smaller Linux executables with full LTO.

- [Step 4](AUDIT-1.8.1.md#4-профилирование-ридера) (Russian): measurements and code changes complete. Opening the reader reads TOML once instead of twice. Linux: 198 / 205 tests, release sizes 50,524,176 / 52,165,184 bytes. Windows GNU: dev check and Clippy. Native Windows untested. Kept `reqwest` 0.12.28.

- **Incident:** an auxiliary profiling test overwrote the local `settings.toml`. No backup was found; previous settings have not been restored. The test was removed and checks were repeated in isolated directories.

- Cache: the FIFO owns pixels and enforces both limits, while Moka holds weak references. Clearing released all 64 test images. Linux: 196 / 203 tests and both release builds; Windows GNU: dev check and Clippy.

- Reader: peak RSS while scrolling through 64 PNGs fell from 308,480 to 94,212 KiB. Rapid page turns sent 2 requests to the local server instead of 64. Linux: 198 / 205 tests, release sizes 50,524,304 / 52,165,312 bytes. Windows GNU: dev check and Clippy.

- [Proposal for `reqwest`](AUDIT-1.8.1.md#отдельное-предложение-по-reqwest) (Russian): keep 0.12.28. In a separate copy, 0.13.5 passed Linux tests and used different trust roots. Windows checks for the candidate covered dependency trees only.

- Removed the direct `http` dependency and explicitly requested `base64/alloc` and test-only `tokio/io-util`. All six normal/build graphs kept the same packages and features. The app uses `async-compat` and all four requested `image` formats.

- `fast_image_resize/only_u8x4`: pixels matched in 32 comparisons. Median dev rebuild time for this crate fell from 1.146 to 0.698 s. Both release sizes after step 3a match step 2. Linux checks passed with 192 / 199 tests. Windows GNU dev check and Clippy passed; native Windows and Windows release builds remain untested.

- [Baseline and report in Russian](AUDIT-1.8.1.md) for `c3f6954`. Step 2 approved: logout, `zbus`, memory limits and a `chrono` migration assessment. HTTP, clipboard and update trust remain unchanged.

- Updated `zbus` to 5.19.1 and 6.9.0. Targeted `cargo deny check advisories` reports only `chrono` for both platforms and editions. Full `cargo audit` still lists inactive `zbus` 4.4.0 via `secret-service`.

- Logout from settings confirms success only after key removal. A GPUI test covers retry on failure and duplicate requests.

- Separate limits for response bodies and page decoding were selected using 223 image headers and 9 API responses. See [measurements and limitations](AUDIT-1.8.1.md#объёмы-данных-и-выбор-лимитов) (Russian).

- Publication and comment times use Jiff 1.1.1. All 110 comparisons with Chrono matched. Linux: 194 / 201 tests, each release grew by 279,368 bytes. Windows GNU: dev check and Clippy. `cargo deny check advisories` passed on four graphs; `cargo audit` still lists inactive `zbus` 4.4.0.

- Removed the crate-wide `dead_code` exemption, unused methods and duplicate logic. Test helpers are isolated. `cargo machete --with-metadata` flagged `embed-resource`, which is required by `build.rs:8` on Windows.

- Linux baseline: formatting, regular check, Clippy, tests (183 / 190), rustdoc, dev and release builds passed for both editions. Release sizes: 47.69 / 49.25 MiB.

- [Step 2 results](AUDIT-1.8.1.md#итоговые-проверки-этапа-2) (Russian): the same Linux checks passed with 192 / 199 tests. Release sizes: 47.92 / 49.48 MiB, up 0.48% for both editions.

- Windows GNU: dev cross-checks and Clippy passed for both editions. Missing D3D11 shaders blocked release checks. 

- [License policy](AUDIT-1.8.1.md#проверка-лицензий): full `cargo deny` passed for both editions (829 / 841 packages) and six target graphs. Distribution notices, license texts and source availability need separate verification.

### Version 1.8.0 — gallery links and system tray (2026-12-29)

- Added gallery link actions, optional system tray and login startup, temporary cache clearing, sign-out confirmation, update checks and tray control for `local-web`.
- Tray menu items use monochrome icons. `local-web` saves a preferred IPv4 address and lets users reset it or choose another address once.
- The browser QR page uses the app palette and logo. Chromium checks with the Midnight theme covered centering at 1280 px and no horizontal scrolling at 360 px; the HTTP test verifies the colors, logo and stylesheet's CSP hash.
- Gallery actions have icons and a compact mode. XWayland smoke checks with mock data covered collapsing to icons, the tooltip, copying the gallery link, and restoring labels when the window widens.
- **Linux:** development checks covered formatting, Clippy, tests (183 for `minimum`, 190 for `local-web`), debug builds and rustdoc; no duplicate GPUI. XWayland smoke checks with mock data covered PNG icons in DBusMenu, saving an address with the checkbox, starting from the tray after restarting the app, a one-time selection, and resetting without stopping the server.
- **Linux with mock data:** checked menu order, restoring Settings and the same gallery page, gallery copy and browser URLs, cache confirmation, quitting, and cancelling or confirming sign-out with a session key. Verified creating and removing the XDG Autostart entry, the QR code in Settings, the one-time link on the clipboard, and opening the loopback QR from a hidden window using a browser stub. The QR page test covers loopback binding, no-store and preserving the invitation on view.
- The update check used a stub GitHub response. Clicking an OS notification and actual startup on the next login, including via the Flatpak portal, were not tested in a desktop session.
- **Windows:** `cargo check --target x86_64-pc-windows-gnu --all-targets` passed for both editions.
- **Release preparation:** reviewed the Russian and English documentation, local links and packaging metadata. Release builds and packaged-app checks are left to the project author.

### Version 1.7.0 — local web access (2026-12-28)

- Mocked Chromium tests verified the tab icon and bilingual `nh-rs · …` title for pairing, sections, search, gallery loading and the current page in both reader modes.
- The install scripts ask for the edition first (Enter selects `local-web`), then for the format; installed filenames stay the same. On Linux, tested prompts and removal with fixture files, older ZIP compatibility, and branch selection and shortcut retention in an isolated Flatpak installation. Stubbed PowerShell tests covered Russian and English prompts, NSIS/MSI asset selection, error handling and temporary-file cleanup.
- **Final 1.7.0 audit:** checked 14 Russian/English document pairs and 247 local links, added the English palette reference, and restored the historical benchmark versions. Formatting, Clippy, debug builds, rustdoc and tests passed for both variants (181 for `minimum`, 186 for `local-web`). Checked the UI dictionaries and 60 web label pairs. Mocked Chromium checks covered live language changes while preserving the search draft and reader page, translated errors, and session expiration. Validated AppStream and `.desktop` metadata and tested installing and removing both Linux ZIP variants with stubs, including installation of an older ZIP.
- Added release editions, edition-aware updates and an explicit switch to `local-web`. Updated release metadata, changelogs and instructions.
- Checked the Russian and English descriptions of the 1.7.0 architecture against the code: navigation, caching, threading, local web access and updates.
- Checks: 181 tests for the standard edition and 186 for `local-web`, Clippy for both editions, `x86_64-pc-windows-gnu` cross-checks and AppStream validation. Stubbed commands verified edition selection and ZIP contents and names; Chromium verified comment heading spacing.
- **Implemented:** optional `local-web` module with catalog, search, details, reader and shared bookmarks, history, theme and language. HTTP on a selected private IPv4 subnet, two-minute one-time pairing, revoke-all sessions, Host/Origin/CSRF checks. The API key and proxy password stay on the PC.
- **Linux:** formatting, Clippy, build and rustdoc in both configurations; 178 tests without the module and 183 with it. No duplicate GPUI; Axum, `if-addrs` and `qrcode` are absent from the ordinary build. AppStream metadata passed validation.
- **End-to-end:** XWayland and Chromium at phone viewport width, with mock API and local test images. Verified QR pairing, search, reader, bookmarks, history, desktop theme/language updates, replay rejection, session revocation and listener shutdown.
- **Windows:** `cargo check` for `x86_64-pc-windows-gnu` with and without the module.

## Version 1.6.0 (2026-12-28)

- **Implemented:** Trending now, grouped tags in gallery details, proxy settings before and after sign-in, six settings sections, and offline storage usage. Russian and English documentation and package metadata were updated.
- **Linux:** formatting, Clippy, all 175 tests, debug build, and rustdoc passed; no duplicate GPUI versions. Local tests covered HTTP proxying with and without authentication, CONNECT 407, SOCKS5 with remote DNS and rejected credentials, switching routes, and no direct fallback. On XWayland with mock data, checked connection settings before sign-in, trending refresh, tag navigation, both settings menu layouts, and the offline storage display.
- **Windows:** formatting, Clippy, all 175 tests, debug build, and rustdoc passed; no duplicate GPUI versions. 
- **GSettings on Linux:** System proxy passed the XWayland connection check through a local proxy without proxy address environment variables. Apply succeeded before sign-in. A local test verified routing and the bypass list. The build, Clippy, rustdoc, and all 176 tests passed after the change.
- **Gallery details:** XWayland mock checks covered the restored card layout in the catalog and bookmarks, the tag block beneath the artists, omission of a missing group, and navigation by clicking a group. Formatting, build, Clippy, rustdoc, and all 176 tests passed.
- **Tags and following:** XWayland mock checks covered matching Back arrows and following a group from gallery details. The GPUI test checked exact `group:…` matching and clearing the button when the query changes. Formatting, build, Clippy, rustdoc, and all 177 tests passed.
- **Screen headers:** XWayland mock checks compared Back positions across the catalog, Trending now, saved lists, Following, Tags, Profile, and Settings, and checked returning from the reader. A GPUI test checked logo alignment with a section icon in the expanded sidebar. Build, Clippy, rustdoc, and all 177 tests passed.
- **Section headings:** XWayland mock checks verified alignment across all eight headers in Russian at 125% scale, including the bookmark export and import buttons. Build, Clippy, rustdoc, and all 177 tests passed.
- **Page-turn areas:** a GPUI test checked the idle and hover highlights in all seven themes, that the unavailable area is absent on the first page, and that continuous scrolling has no highlights. Clicks on both sides were checked in LTR and RTL. Formatting, Clippy, rustdoc, and all 178 tests passed; AppStream metadata validated.

## Version 1.5.2 (2026-12-27)

- **Implemented:** fixed page sizing to fill the available window height in single-page mode; version and release notes updated.
- **Checks:** fmt ✅ · page navigation test ✅ · clippy ✅

## Version 1.5.1 (2026-12-27)

- **Implemented:** five themes, round accent and background previews, and a reader page-tint toggle. Both READMEs include screenshots of the new themes. Cargo, package metadata and bilingual documentation use the same version.
- **Development checks:** Clippy, 168 tests and a debug build passed before the version bump. All seven previews and switching to the light theme were checked on Linux/XWayland with mock data.

## Version 1.5.0 (2026-12-27)

- **Implemented:** updated the version to 1.5.0; added language selection, complete English UI localization, English documentation, README screenshot guidance and bilingual contribution guides.
- **Translation note:** the English interface and documents were prepared with AI assistance and may contain errors.
- **Development checks:** formatting, Clippy, 167 tests, Linux debug build, rustdoc and `git diff --check` passed; no duplicate GPUI versions. On Linux/XWayland with mock data, checked first launch, invalid-key message, language switching and persistence, and return to the entered query.

## Stage log

### Stage 0 — Bootstrap (2026-12-21)

- **Done:** renamed the package to `nh-rs`; aligned `.gitignore` with section 14; created `PLAN.md`, `PROGRESS.md`, `CHANGELOG.md` and `docs/` skeletons; updated README from the section 16 template.
- **Checks:** fmt, Clippy, tests, build, docs and Linux passed; Windows was not checked.
- **Plan deviations:** none.
- **Issues/blockers:** GPUI built on Arch Linux without extra development packages because fontconfig/xkbcommon were already installed; other distributions may need the package list in section 10 of `AGENTS.md`.
- **Next:** stage 1, GPUI spike window with Input and Button.

### Stage 1 — Spike (2026-12-21)

- **Done:** pinned `gpui = 0.3.0`, `gpui_platform = 0.3.0` (Linux/Windows targets; `font-kit, wayland, runtime_shaders, x11`), `gpui-component = 1.0.0` and `gpui-kit-assets = 1.0.0`; added masked Input and Button spike in `src/main.rs`; documented versions and component usage.
- **Checks:** fmt, Clippy, tests, build and docs passed; Linux window opened and ran for eight seconds; Windows was not checked. `cargo tree -d` shows one GPUI version.
- **Plan deviations:** added `gpui-kit-assets`; without its icon bundle, component icons such as the masked-input eye render empty.
- **Issues/blockers:** none; `cargo tree -d` shows one `gpui` version (0.3.0), with no duplicates.
- **Next:** stage 2, keyring and Linux fallback, Onboarding and storage-choice screens on `MockMangaApi`.

### Stage 2 — Secrets and onboarding (2026-12-21)

- **Done:** `secrets/` includes the `SecretStore` trait, `KeyringStore`, `SessionStore` and Linux-only age `PassphraseFileStore`; `api/` includes `MangaApi::validate_key`, `MockMangaApi`, `NhentaiClient` on reqwest + rustls, 401/403/429 and `Retry-After` handling, `ApiError`, and `AuthenticatedClient` with `set_sensitive`; `settings.rs` provides TOML settings, `secret_backend` and atomic writes. Onboarding has a masked key field, passphrase and confirmation fields for `passphrase_file`, **Forgot password**, and the storage-choice screen from §6.2, including saving the selected backend and recreating Onboarding with it.
- **Checks:** fmt, Clippy, build and docs passed; 28 tests cover the wiremock client, key leakage, passphrase-file round trip, permissions and deletion, and settings round trip; Linux passed. `cargo check --target x86_64-pc-windows-gnu` could not run because `mingw-w64-gcc` was unavailable and installing system packages is outside the agent's task. All `cfg(target_os)` matches were reviewed manually and are exhaustive for both OSes; Windows remains not checked.
- **Plan deviations:** passphrase and confirmation fields were integrated into Onboarding rather than a separate screen. Section 6.2 does not require a separate screen, so this reduces transitions; the decision is recorded in section 18 of `AGENTS.md`. The **Do not save** fallback (session) is implemented as a backend without a separate UI confirmation.
- **Issues/blockers:** none.
- **Next:** stage 3, Library and Details navigation on mock data.

### Stage 3 — Mock application skeleton (2026-12-21)

- **Done:** Library (`src/ui/library.rs`) provides `gpui-component::List`, built-in search, pagination by 25 as in the early `/galleries/search` plan, and header `‹` / `›` buttons. Details (`src/ui/details.rs`) shows title, `media_id`, page count and page list. Onboarding → Library → Details → Library navigation uses `cx.observe` for Onboarding results and Details Back, plus `cx.subscribe` to `ListEvent::Confirm` for opening a gallery. `GalleryDelegate` searches by title and paginates; the Confirm row index is mapped through the delegate with the page offset. Mocks contain 30 galleries across two pages. Delegate unit tests cover pagination, search and page boundaries.
- **Checks:** 31 tests, fmt, Clippy, build, rustdoc and `cargo tree -d` passed; the Linux window opened for six seconds without a crash; Windows was not checked.
- **Plan deviations:** `MangaApi`, models and mocks were implemented during stage 2, ahead of plan, and only connected to the UI here. Pagination was client-side (the delegate sliced the list into groups of 25); real `/galleries` `page` / `per_page` handling was deferred to stage 4.
- **Issues/blockers:** fixed a test-discovered mismatch between `gallery_at` and `items_count` at a page boundary.
- **Next:** stage 4, real API catalog/search/details, wiremock and rate limiting.

### Stage 4 — Real API (2026-12-21)

- **Done:** `NhentaiClient` (reqwest + rustls) implemented key validation (`GET /user/profile` at the time), catalog, search (`GET /search`, always 25 per page), details, popular and random. Tag lists and tag search, tag ID resolution and tag catalogs were added later and are documented in the current `docs/API.md`. Models in `src/api/models.rs` were checked against recorded live responses from the nhentaipy reference client and `payloads/`: the pagination envelope `{result, num_pages, per_page, total}` is accepted through a tolerant deserializer, as is a bare array; details use `title`, `cover`, `tags` and `pages`. The client token bucket is 120 requests per 60 seconds and returns local `RateLimited` without a network request when empty. Server 429 responses read `Retry-After`, capped at 60 seconds, and expose it through `ApiError::user_message()`. The UI uses `ApiHandle`; `GalleryDelegate` has server pagination, a 300 ms debounced search and generation counters; `DetailsView` loads details by ID. `NH_RS_MOCK_API` selects the mock, and `NH_RS_API_BASE_URL` overrides the API base URL. `MockBackend` was removed. API, architecture, development and security documentation were synchronized.
- **Checks:** 53 tests (about 19 wiremock client tests, serde tests for recorded live forms, mock tests, key-leakage tests, secrets, settings and Library delegate tests), fmt, Clippy, build, rustdoc and `cargo tree -d` passed; the Linux mock window opened for six seconds. Windows was not checked. The live API was unavailable from the developer machine because of timeout/connection reset; validation used wiremock and recorded live responses.
- **Plan deviations:** the actual search path is `/search`, as in live responses, rather than `/galleries/search` in section 2.2 of `AGENTS.md`; this is recorded in section 18. Automatic 429 backoff was deferred to stage 6, where the error was shown with a Retry button. Lazy startup key validation from §6 step 2 was also moved to stage 6; at this point the application always started with Onboarding.
- **Issues/blockers:** the live API was unavailable, so the criterion “catalog, search and details open” could not be checked on the live network; it is recorded as an open question below.
- **Next:** stage 5, reader and image cache.

### Stage 5 — Reader and image cache (2026-12-21)

- **Done:** `images/` provides `ImageLoader`, a memory → disk → network pipeline with i1–i4 mirror rotation (FNV hash of the path plus a shift after 5xx), `Semaphore(4)`, `image` decoding for jpeg/png/webp, `fast_image_resize` downscaling above 2048 px, and RGBA → BGRA `RenderImage`. `images/cache.rs` provides a moka `MemoryCache` with byte accounting, an insertion queue and oldest-entry eviction, plus `DiskCache` under `cache_dir()` with SHA-256 URL names and atomic temp + rename writes. `ui/reader.rs` uses native `gpui::list` and `ListState` virtualization; placeholder height comes from `PageInfo.width/height` and viewport width; the next three pages preload from scroll/render handlers; it has Back, current-page indicator and Retry. Details → Read → Reader → Details uses the notify/take pattern. Decoding and disk work run on `background_executor`; UI state is applied on the main thread; weak entity references make exited-reader tasks no-ops. Dependencies added: `image`, `moka` (`sync`), `fast_image_resize`, `sha2`, and `tokio` (`sync` for `Semaphore`; `futures` 0.3.34 has no semaphore). Tests: five cache tests, nine loader tests (seven wiremock tests for round trip, memory/disk cache, mirror rotation, 404, invalid bytes and downscaling, plus two URL tests), and four reader tests (two placeholder-height tests and two `TestAppContext` headless UI tests for disk-cache rendering and network loading). A runtime bug was found and fixed: `spawn_load` must wrap reqwest futures in `async_compat::Compat` because the GPUI executor has no Tokio context; the network UI test is a regression test.
- **Checks:** 71 tests, fmt, Clippy, debug/release builds, rustdoc and dependency checks passed; Linux mock launch passed for ten seconds without a crash. Manual reader navigation was outside the smoke test; render and loading pipelines are covered by headless UI tests. Windows and live image CDN were not checked.
- **Plan deviations:** `Semaphore` uses `tokio::sync`, not `futures`, because futures 0.3.34 has no semaphore and Tokio was already in the reqwest dependency graph. Moka byte limits use own accounting because moka counts entries rather than bytes. CDN image requests do not send authorization, as required by §2.3. Added comma-separated `NH_RS_IMAGE_HOSTS` for offline tests, analogous to `NH_RS_API_BASE_URL`.
- **Issues/blockers:** live CDN unavailable; wiremock and host override cover the pipeline.
- **Next:** stage 6, settings, key lifecycle, themes and 429 retry.

### Stage 6 — Settings and core polish (2026-12-21)

- **Done:** Settings (`src/ui/settings.rs`) provides Dark/Light theme selection (active choice uses the primary color), Change key (recreates Onboarding), Log out (deletes the key through the selected backend and returns to Onboarding), and Back; Library has a Settings button. Actions use flags observed/taken by AppView. `src/ui/theme.rs` stores the §9 dark/light palettes as GPUI globals (`set_palette` / `current_palette`). A theme change writes `settings.toml`, updates the palette and calls `gpui_component::Theme::change`, repainting all windows without recreating screens; palette values are read during render. Hard-coded colors were replaced in onboarding, Library, Details and Reader. `main` applies the configured theme before opening the window.
- Key lifecycle (§6): startup keyring read runs on `background_executor` in a Boot screen. Found key → Library with lazy validation; `NoEntry` → Onboarding; storage error → StorageChoice (Retry queries keyring again; Windows uses the same screen). Session and PassphraseFile go directly to Onboarding. A 401/403 from catalog/search or Details sets `key_rejected`; AppView deletes the key in the background and returns to Onboarding with a notice (`notice` parameter: rejected key, logout or enter a new key).
- Automatic 429 retry: `Client::send` uses a request factory because `RequestBuilder` is not `Clone`; it retries once after `Retry-After` using `tokio::time` (`time` feature), only when the wait is ≤ 5 seconds. Longer waits remain a user-facing error. Local token-bucket exhaustion does not sleep because it is the client-side limit, not a server 429. `MockMangaApi::set_unauthorized` injects 401/403 on content endpoints for lazy-validation tests.
- Documentation: created `docs/USER_GUIDE.md` (first launch, catalog, reading, settings and security); updated Architecture, Security, README (stage badge 6/10), Changelog and Plan.
- **Checks:** 79 tests (71 previous + 8 for §9 theme, `key_rejected`, mock Unauthorized hook and 429 retry), fmt, Clippy, build, docs and `cargo tree -d` passed; Linux mock window opened. Windows was not checked (cfg paths manually reviewed); live API/CDN were unavailable.
- **Plan deviations:** only Dark/Light themes, no System mode, because `gpui-component` 1.0.0 `ThemeMode` has only Light/Dark. The 429 retry is once and only for `Retry-After` ≤ 5 seconds to avoid blocking for tens of seconds. Added a Boot screen while the blocking D-Bus/keyring request runs.
- **Issues/blockers:** live API/CDN unavailable; behavior covered by wiremock and mock mode (see open questions).
- **Next:** stage 7, tags and filters, detailed and agreed in the plan.

### Stage 7 — Tags, artists, groups and filters (2026-12-21)

- **Detailing:** recorded in `PLAN.md` (§12); the user agreed on 7b’s saved filter preset (language + exclusions + sort); recorded in section 18 of `AGENTS.md`. Split into 7a (tag lists through `GET /tags/{type}` + `/galleries/tagged` navigation) and 7b (saved filter preset).
- **Substage 7a done:** API adds lowercase-serde `TagType` (seven types), `list_tags` and `tagged_galleries` to `MangaApi`, `NhentaiClient` public endpoints without an authorization header, and `MockMangaApi` with `mock_tags` and gallery references. `ui/tags.rs` has type tabs, name/count rows, client-side substring filter, `‹` / `›` pagination and generation counter. `GalleryDelegate` / `LibraryView::tagged` supports tag mode: search overrides the tag; clearing search restores the tag list; heading is **Tag: {name}**. Library has a Tags button; Details tags are clickable via `take_tag_clicked`; AppView routes through `Screen::Tags` and `open_tagged_library` / `pending_tag`. Lazy key validation is covered on Tags.
- **7a checks:** 88 tests, fmt, Clippy, docs, `cargo tree -d` (no duplicate gpui/gpui-component/secrecy), Linux mock smoke passed. Windows and live API/CDN not checked; wiremock and mocks cover behavior.
- **Substage 7b done:** `settings.rs::Filters` stores language, excluded tag slugs and sorting in `settings.toml`; `compile()` creates `/search` query `language:<lang> -tag:<slug>…`, `is_active()` does not activate search for sort alone, and `sort_param()` extracts sorting. `MangaApi::search` and `tagged_galleries` accept optional sort; the client sends it only when set. Mock search handles preset exclusions by mock tags and ignores language. `GalleryDelegate::plan()` routes catalog/tag/search and applies the preset to user queries; `LibraryView::refresh_filters` refreshes results and labels filtered catalog **Catalog · filters**. Settings contains language, comma-separated exclusions and sort, writes TOML and sets `filters_saved`; AppView refreshes Library after save. Tests cover compilation/activity/TOML roundtrip, four routing cases, wiremock sort present/absent and mock preset.
- **7b checks:** 98 tests, fmt, Clippy, docs, dependency tree and Linux smoke passed. Live API/CDN unavailable, so accepted sort vocabulary was not checked; the preset intentionally accepts free text.
- **Plan deviations/issues:** none. Substages closed with commits `18d7c33` / `13af55c` and tags `stage-7a` / `stage-7b`; full stage Definition of Done passed and `stage-7` was placed on the closing commit.
- **Next:** stage 8, bookmarks and reading modes.

### Stage 8 — Bookmarks and reading modes (2026-12-21, complete)

- **Detailing/decision:** `PLAN.md` records local-only favorites/history (`store.rs`: `bookmarks.json` / `history.json`, atomic writes, limit 100); page and RTL switches in Reader plus `reader_mode` / `reader_rtl` in `settings.toml`; offline **Download for offline** on Details preloads via `ImageLoader` with semaphore 4. Recorded in §18 of `AGENTS.md`; split into 8a (storage, favorites and history) and 8b (reader modes and offline).
- **Substage 8a done:** `src/store.rs` has `BookmarkEntry` / `HistoryEntry`, load/save through `atomic_write` from `settings.rs` (corrupt file → empty list with warning), `toggle_bookmark`, `remove_bookmark`, `record_reading` (limit 100, deduplicate by ID, newest first), `last_page_for` and dependency-free `format_unix_date` (Hinnant algorithm). `ui/saved.rs` has Favorites/History modes, Details navigation and bookmark removal; Library buttons set a take flag for `Screen::Saved`. Details has ☆/★ toggle and **Continue from page N**, with `ListState::scroll_to` anchor; Reader opens at the requested page and exposes `history_entry()`. AppView records reader history in `background_executor`; `open_gallery` takes a `u64` ID. Five store tests cover round trip/toggle, cap/dedup/order, corrupt file, last-page lookup and date format.
- **8a checks:** 103 tests (98 + 5 store), fmt, Clippy, build, warning-free rustdoc, dependency tree and Linux smoke passed. Windows and live API were not checked; the feature is local. A test caught a date-constant bug before commit; it was fixed.
- **Substage 8b done:** `settings.rs` has `ReaderMode` (`continuous` / `page`, default continuous), `reader_rtl` and `save_reader_settings` for updating only those fields. Serde tests cover round trip, empty-file defaults and invalid-value fallback in `load`. Reader page mode shows one page and `‹ Back` / `Next ›`, preloads current ±1 through shared `spawn_load`, clamps navigation, and saves Mode/RTL switches immediately. Returning to scroll mode anchors the list at the current page; RTL reverses page-mode buttons. Details **Download for offline** preloads all pages through shared `ImageLoaderHandle`; heavy work uses `background_executor` + `Compat`, with the loader’s semaphore limiting concurrency to four. The button shows progress; failures are skipped and counted, with final offline/error status. Five added tests cover preload bounds, page navigation/clamping and four button-label states.
- **8b checks:** 108 tests, fmt, Clippy, build, rustdoc, dependency tree and Linux smoke passed. Windows/live API/CDN not checked; offline preload was also tested headlessly from disk cache.
- **Plan deviations/issues:** preload is scheduled per page rather than one shared loop; semaphore remains inside `ImageLoader`, allowing independent progress/errors and retrying only missing pages from cache. No blocker. Substages closed with `stage-8a`, `stage-8b` and `stage-8`; the full stage Definition of Done passed.
- **Next:** stage 9, detail export/following.

### Stage 9 — Export and following (2026-12-21)

- **Detailing/decision:** CBZ uses ZIP `CompressionMethod::Stored` and `zip` 9.10.0 without features; no torrent endpoint in nhentai v2. `ImageLoader::load_raw` keeps original bytes. Archive directory uses the user Downloads directory; batch export covers the current Library page. Local following is in `data_dir/followed.json`, for artist/group tags; there is no push-new-work API, so checks are manual. Split into 9a (CBZ export) and 9b (following), each with its own commit and tag.
- **Substage 9a done:** `load_raw` returns source bytes without decoding (disk → network, semaphore, mirror rotation, best-effort disk write) and has three tests. `src/export.rs` adds `sanitize_stem` (replaces forbidden/control characters with `_`, trims trailing characters, max 80 characters, fallback `gallery-{id}`), `entry_name` (`{number:03}.{ext}`) and `CbzBuilder` (Stored ZIP, temp + rename, Drop cleanup), with ten export tests. Details **Save CBZ** runs sequential `load_raw` calls on `background_executor` + `Compat`, displays page progress, skips failed pages and reports the saved filename. Library **Export page** resolves each gallery by ID through `api.gallery`, exports each CBZ and reports gallery progress. Total test count: 123.
- **9a checks:** 123 tests, fmt, Clippy `-D warnings`, build, warning-free rustdoc, dependency tree and Linux smoke passed. Windows and live API/CDN not checked; export uses wiremock and mocks.
- **Substage 9b done:** `store.rs` adds `FollowedEntry` and atomic `followed.json` (`toggle_followed`, `remove_followed`, `load_followed`, `is_followed`) with lazy deserialization. TagsView has Follow/Unfollow for Artists and Groups and caches followed IDs in a `HashSet<u64>`, refreshed on tab change and toggle. `ui/followed.rs` shows type/date, opens tag-mode Library through `GET /galleries/tagged`, supports unfollow and empty state, and explains that new-work checks are manual. Library and AppView provide Following navigation and take flags. Four tests bring the total to 127.
- **9b checks:** 127 tests, fmt, Clippy `-D warnings`, build, rustdoc, dependency tree and Linux smoke passed. Windows/live API were not checked; following is local and does not require network.
- **Plan deviations:** downloads path uses `directories::UserDirs::download_dir()` (XDG_DOWNLOAD_DIR / FOLDERID_Downloads), not `ProjectDirs::download_dir()`: in `directories` 6.0 that method exists only on `UserDirs`; behavior remains the user's Downloads directory.
- **Stage close:** no problems or blockers. Definition of Done passed; commit `feat(stage-9)` and tag `stage-9`.

### Stage 10 — Release (2026-12-21)

- **Done:** Cargo release profile (`lto = "thin"`, `codegen-units = 1`, `strip = true`; binary reduced from 74 MB to 45 MB); Debian package metadata in `Cargo.toml` (`[package.metadata.deb]`: maintainer, copyright, extended description and binary/desktop/icon assets); `assets/logo.png` (ImageMagick, 512×512, §9 palette) and `assets/io.github.skadi_project.nh_rs.desktop`; `packaging/windows/nh-rs.nsis` (per-user `$LOCALAPPDATA\Programs`, shortcuts and uninstall registration); `packaging/make-zip.sh` (portable ZIP via Python 3, no external `zip` utility); `.gitignore` release patterns `/dist/`, `*.AppImage`, `*-setup-x64.exe`.
- **Artifacts:** `cargo build --release` completed in 6m 46s and passed mock smoke. `cargo deb` produced `target/debian/nh-rs_0.1.0-1_amd64.deb`; control/data structure and binary/desktop/icon contents were checked. linuxdeploy + appimagetool continuous builds produced `nh-rs-0.1.0-x86_64.AppImage` (18.5 MB), with mock smoke; linuxdeploy bundled NEEDED libraries (xkbcommon/xcb/dbus/systemd) with `$ORIGIN` rpath. `dist/nh-rs-0.1.0-linux-x86_64.zip` contains binary, LICENSE and README. Documentation and badges were updated to 0.1.0.
- **Checks:** 127 tests, fmt, Clippy `-D warnings`, debug/release builds, `cargo tree -d`, warning-free docs and Linux smoke (debug/release/AppImage) passed; live API was checked at that time. Windows was not checked because no machine was available; NSIS script/commands require target-system verification. DEB structure was checked but not installed (Arch has no dpkg); `Depends` was empty because `dpkg-shlibdeps` was unavailable. Flatpak was not built because flatpak-builder and installation permissions were unavailable.
- **Issues/blockers:** none.
- **Next:** project is ready for 0.1.0; publish artifacts and dynamic README badges when the repository is published.

### Key-validation fix after 0.1.0

- `GET /api/v2/user/profile` returned 404, while the onboarding screen treated that response as an invalid key. Validation moved to the current OpenAPI `GET /api/v2/user`; a test key returned 200 and anonymous access returned 401.
- Onboarding now distinguishes network failures, service errors and rate limits. Failed validation never saves the key.

### Catalog, reader and settings fixes after 0.1.0

- Catalog search uses a separate field and updates query state and results together with the list.
- The page list occupies the visible reader area and shows a message when there are no pages. Settings writes show confirmation directly in the UI.
- Search and CDN received direct HTTP checks; end-to-end UI scenarios use mocks.

### Navigation, previews and page reading after 0.1.0

- The shared Home button clears the query and selected tag without changing saved filters; leaving Reader saves reading history.
- Catalog now shows thumbnails; Details shows the cover, comma-separated tags and clickable page previews. Visible thumbnails load through the shared cache.
- GPUI checks cover clicks at both edges of page-mode Reader, in both directions.

### Catalog grid after 0.1.0

- Catalog, search and tag collections show up to 25 galleries in five columns. Cover width depends on the window, and lower rows are available through scrolling.
- Cards open Details by ID. A new query resets scrolling.

### Automatic search and history grid after 0.1.0

- Automatic search waits one second after typing; the Search button and Enter submit immediately.
- History shows up to 100 preview cards in ten columns. The thumbnail path is saved while reading, and visible older records request missing data sequentially.

### Shelf after 0.1.0

- The selected Shelf design was implemented in GPUI. Sidebar navigation collapses below 1000 px. Cards have local favorites, and the bottom of the panel resumes the latest work. Grid sizes adapt to the window.
- Application and component colors follow §9.

### Favorites, search and export after 0.1.0

- Added a shared saved-work grid and ID-based previews for old bookmarks. Authors and tags use `POST /tags/search` instead of filtering one loaded page. Live author-prefix and `pages:=24` / `pages:>=100` examples were checked.
- Added a page-count filter in Settings. CBZ export initially ran from Details only, with folder selection, displayed path and explicit permission for automatic reuse. 133 tests passed. The system folder picker and Windows were not checked at that time.

### Back navigation and following checks after 0.1.0

- Added transition history, a Back button in the catalog and an action row in Settings.
- `followed.json` stores filters, gallery IDs and new IDs. When a check fails, the previous list is retained.

### Offline library after 0.1.0

- The Offline grid shows Delete on hover; Details always shows it.
- Settings has separate confirmed cleanup actions for cache and downloaded works.
- Added persistent local copies, the downloaded-work grid, deletion confirmation, catalog-density persistence and higher-contrast tag tabs.

### Storage confirmation dialogs

- Added a shared GPUI dialog with wrapped text and the selected theme palette for clearing cache, deleting all offline copies and deleting one work.

### Authors on cards

- Checked live `GET /tags/ids`: 42 tags for three works were returned in one request.
- Author links open a filtered catalog.

### Version 1.0.0 — About

- Added package and installer version, repository address, icon links and embedded changelog. Manual update checking compares versions with SemVer.
- 140 tests passed, including GitHub Releases wiremock tests. fmt, Clippy, rustdoc and both Linux profiles passed; there are no duplicate GPUI versions.
- Contents of AppImage, ZIP and DEB 1.0.0 were built and checked. DEB `Depends` was empty because `dpkg-shlibdeps` was unavailable.

### Version 1.1.0 (2026-12-25)

- **Done:** doubled the Details cover from 136×192 to 272×384 px; added a persistent 100×140 ↔ 200×280 page-preview switch; holding the left mouse button on a preview for 0.5 seconds opens a full-resolution overlay until release, while a short click opens Reader; added unrestricted-width `ImageLoader::load_full`.
- **Documentation:** updated `README.md`, `BUILD.md`, `docs/USER_GUIDE.md`, `docs/ARCHITECTURE.md`, `docs/DEVELOPMENT.md`, `CHANGELOG.md`, AppStream metadata and the NSIS version.
- **Checks:** `cargo fmt --all`, `cargo check` and Linux passed; Windows passed at that time. No deviations, issues or blockers.

### Version 1.2.0 (2026-12-26)

- **Done:** connected mouse side buttons to AppView Back/Forward history; added centered bottom catalog pagination with page-number input; added 100/125/150% settings scale and integrated it with the GPUI theme so text, fields and buttons change with the grid; added aggregate offline-download progress. After feedback, removed the internal shell status row because it consumed screen space; unified app ID, desktop file and Linux icon name. Added shared single-line field focus handling: cursor and outline hide after Enter or an outside click.
- **Documentation:** updated README, BUILD, user, architecture and development guides, changelog, plan, progress, AppStream metadata and NSIS version.
- **Checks:** Linux `cargo fmt --all -- --check`, Clippy with `-D warnings`, 144 tests, build and warning-free rustdoc passed. Wayland with `MockMangaApi` checked 100/125/150% Settings scale, catalog grid changes and scale persistence after theme changes and restart.
- **Plan deviations:** none.
- **Issues/blockers:** none.

### Manual builds

- `BUILD.md` documents Linux/Windows dependencies and package formats. Linux build, ZIP and AppImage packaging, `cargo vendor` preparation and reading metadata without a network were checked. Flatpak and Windows were built; DEB installation was not checked.

### Unified artifact directory

- `packaging/build-linux.sh` and `packaging/windows/build.ps1` save finished releases under `dist/`. Linux 0.1.0 and 1.0.0 builds were moved there; DEB 0.1.0 was restored from saved pieces. Binaries were compared with ZIP and DEB contents.
- BIN, ZIP, DEB and AppImage were built and checked in a separate directory while retaining the previous version. Flatpak was not checked.

### Debian 13 DEB and AppImage on Arch

- On Arch, `deb` builds in Docker with Debian 13 amd64 and a separate cache. Package name, architecture and dependencies are checked before moving the result into `dist/`; if Docker is unavailable, the previous DEB is preserved.
- AppImage automatic `linuxdeploy` download and cached repackaging without a separate `appimagetool` were checked.
- `bash packaging/build-linux.sh bin zip appimage deb` completed successfully and preserved all four 0.1.0 files. The 1.0.0-1 package was installed through APT in a clean `debian:trixie-slim`; Depends, `ldd`, binary, desktop shortcut and icon were checked. GUI launch in Debian was not checked.

### Windows window, fonts and installers

- The EXE uses the GUI subsystem and icon resource ID 1; the window title is `nh-rs`; available fonts are selected at startup. Both GPUI warnings were absent in a Linux mock launch, and theme switching was checked.
- Windows x64 EXE, ZIP, NSIS and MSI were built in `dist/` through a GNU cross-build from Linux; shaders used `fxc.exe` from the Windows SDK. PE header, Win32 icon loading and ZIP contents were checked. Under Wine, NSIS installation, the MSI wizard, MSI installation, replacement of the earlier 1.0.0 package, Start-menu shortcut and removal were checked.
- fmt, Clippy, 140 tests and rustdoc passed; there are no duplicate GPUI versions.

### AppStream for AppImage and Flatpak

- `linuxdeploy` receives an explicit desktop-entry path. AppImage and Flatpak use shared AppStream metadata. The root `build.rs` is included in DEB and Flatpak source trees.
- AppImage, Flatpak and Docker DEB were rebuilt on Arch. `appstreamcli validate`, AppImage shortcut and links, temporary Flatpak repository import, the AppStream directory and its icons were checked. Docker without Buildx reports the legacy-builder warning. Flatpak launch was not checked.

### Build optimization for 1.2.0 (2026-12-26)

- Reduced `dev` debug information and removed the AVIF encoder. A clean Linux build took 52.61 s instead of 64.84 s; see [comparison and method](BUILD_BENCHMARK_EN.md).
- Across three pairs of clean `release` builds, average time increased from 173.47 to 177.05 s (+2.06%). Linux fmt, Clippy, 144 tests, rustdoc and dev/release builds passed; no duplicate GPUI versions.

### Version 1.3.0 (release preparation)

- **Done:** added JSON bookmark and following import/export with deduplication, `packaging/install-linux.sh`, per-type saved tag sorting and a Follow button in artist catalogs. Cargo version was updated to 1.3.0.
- **Interface:** grids use available width after accounting for sidebar and scale. The tag table has up to five columns and every row on the current API page; arrows switch pages without dividing them into sections. Following has up to five columns and 30 records per page. The sidebar button is separate from the logo, which opens Home. Follow controls remain on the same line as artist/group names.
- **Documentation:** updated `README.md`, `CHANGELOG.md` and the documents under `docs/`.
- **Card authors:** the catalog loads authors when tags are incomplete or a batch request fails; old local cards use the same request when names are missing.
- **Titles and publication:** the full title is available on card and Reader hover. Details shows publication date/time in the computer's time zone.
- **Checks:** `cargo fmt --all -- --check`, 154 tests (including author recovery, publication time, a 120-tag table and five Following columns), Clippy with `-D warnings`, build, warning-free rustdoc, `bash -n packaging/install-linux.sh` and `cargo tree -d` passed; there are no duplicate GPUI versions. Linux was checked locally and the Windows build was checked locally. Documents were synchronized to 1.3.0.

### Version 1.4.0

- **Done:** updated Cargo version and installation metadata to 1.4.0; added account-favorites synchronization, comment and profile reading, AppImage/portable ZIP updates with size and SHA-256 checks, and Linux installation removal. Fixed checkbox accent color and sidebar-width animation; disabling animation applies immediately and persists.
- **Checks:** fmt, Clippy, 163 tests, Linux debug/release builds, rustdoc, `cargo tree -d` (no duplicate GPUI versions), `git diff --check` and an `x86_64-pc-windows-msvc` type check passed. Built and checked `dist/nh-rs-1.4.0-linux-x86_64.zip`. Mock GUI checked the checkbox in both themes, disable persistence, collapse/expand, add/remove favorites, comments and both profile forms. A fake HOME checked ZIP installation, canceled removal, AppImage/ZIP removal and Flatpak/APT calls through stubs. GitHub Releases checking returned “No updates” for 1.4.0 while 1.3.0 was published.
- **Check limitation:** update installation was tested with test artifacts; upgrading to a newer published release was not checked.

### Separate Profile screen (2026-12-27)

- **Done:** moved Profile from Settings to the sidebar; it displays `GET /user`, supports refresh and opens official settings for editing. The service hides email for API-key sessions.
- **Checks:** Linux mock UI checked Catalog → Profile → Settings and Back/Forward. A local API checked initial load and a second `GET /user` through **Refresh profile**. Later removed the email row, replaced `avatars/yomi.png` with the nh-rs icon and checked public profile navigation to `/users/7186444/diasvixub`. 165 tests, Clippy, Linux build, rustdoc and the Windows MSVC type check passed in that recorded run.

### Comment publishing handoff (2026-12-27)

- **Done:** **Write a comment** opens the gallery page with `#comments` in the default browser. Removed the duplicate button, embedded browser and its dependencies; Flatpak again uses Freedesktop 25.08.
- **Checks:** fmt, Clippy, 165 tests, Linux build, rustdoc, Windows MSVC type check and dependency check passed in that run; no duplicate GPUI versions. On Linux/XWayland, clicking a mock card passed `https://nhentai.net/g/1/#comments` once to a test `xdg-open` stub.
- **Artifacts:** BIN, ZIP, AppImage and Flatpak were updated. ZIP integrity and the AppImage first-launch window were checked.

### Linux shortcut uninstall (2026-12-27)

- `packaging/uninstall-linux.sh` finds `.desktop` shortcuts for the selected installation by its launch command in the user application menu and desktop, then removes them after confirmed application deletion. Temporary `HOME` tests covered AppImage, ordinary and old ZIP installations, non-default XDG paths, symbolic links, cancellation and retaining shortcuts belonging to other installations. Flatpak and APT were tested with command stubs.

### Linux shortcut installation (2026-12-27)

- `packaging/install-linux.sh` adds separate AppImage and portable ZIP shortcuts to the application menu. Temporary `HOME` tests with test artifacts covered installation, reinstall, `desktop-file-validate`, GIO launch from paths containing spaces and special characters, and shortcut removal. DEB and Flatpak use package-provided shortcuts; package-manager calls were tested with stubs.
