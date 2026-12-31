# Development

[Русская версия](DEVELOPMENT.md)

> English translation of [DEVELOPMENT.md](DEVELOPMENT.md). This document is AI-assisted and may contain errors.

Step-by-step dependency, build and packaging instructions are in [BUILD_EN.md](../BUILD_EN.md), with sections for [Linux](../BUILD_EN.md#linux) and [Windows](../BUILD_EN.md#windows). The environment and recorded check results are described in [TEST_MACHINE_EN.md](TEST_MACHINE_EN.md).

## System dependencies

### Linux development

Install development packages for Wayland/X11, xkbcommon, fontconfig, Vulkan, and GLib/GIO. OpenSSL is not required because HTTP uses rustls.

```bash
# Debian / Ubuntu
sudo apt update
sudo apt install build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 \
  libdbus-1-dev libfreetype-dev libglib2.0-dev gsettings-desktop-schemas dconf-gsettings-backend

# Fedora
sudo dnf install gcc pkgconf-pkg-config fontconfig-devel \
  wayland-devel libxkbcommon-devel libxcb-devel libxkbcommon-x11-devel \
  vulkan-loader dbus-devel freetype-devel glib2-devel gsettings-desktop-schemas dconf

# Arch Linux
sudo pacman -Syu --needed gcc pkgconf fontconfig \
  wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader dbus freetype2 \
  glib2-devel gsettings-system-schemas dconf
```

> On the developer’s rolling Arch Linux machine, `cargo build` with GPUI worked without additional installation because the required libraries were already present.

### Windows development

- Use the `x86_64-pc-windows-msvc` toolchain, Visual Studio Build Tools and the Windows SDK.
- On Windows, `build.rs` uses `embed-resource` 3.0.12 to compile `assets/nh-rs.rc`. The icon must have resource ID `1`, which GPUI looks for in the EXE resources. Installers use the same `assets/nh-rs.ico`. For [MSI](../BUILD_EN.md#msi), the script loads `WixToolset.UI.wixext` at the same version as the WiX CLI.
- Other requirements follow the documentation for the selected GPUI version:

```text
Visual Studio 2022 Build Tools (or Community) with the “Desktop development with C++” workload
MSVC C++ build tools for the target architecture
Windows 10 or Windows 11 SDK
```

### macOS development

- Native builds require macOS with Xcode Command Line Tools; cross builds from
  Linux/Windows are impractical — `ring` and `cc` need the macOS SDK (M0 spike
  result, `docs/plan.md`).
- Checks and builds run in CI (`.github/workflows/macos.yml`, native
  `macos-latest` runners): the `check` job runs `cargo check` for
  `aarch64-apple-darwin` and `x86_64-apple-darwin`; the `package` job runs
  `packaging/build-macos.sh` and uploads `dist/nh-rs-<version>-macos-universal.dmg`
  as the `nh-rs-macos-universal` artifact (30-day retention).
- macOS-specific dependencies in `Cargo.toml`: `keyring` with `apple-native`
  (Keychain) and `reqwest` with `system-proxy` (system HTTP/HTTPS proxy).
- Tray, autostart and portable updates are no-ops on macOS (`platform` modules
  in `src/desktop/tray.rs`, `src/desktop/autostart.rs` and
  `src/updates/portable.rs`); `tray_available()` returns `false` and the
  corresponding settings items are hidden (M1 stage).

## Build and run

System locale detection uses `sys-locale`. Settings support `system`, `russian` and `english`. Static translations live in `src/ui/i18n.rs`; dynamic messages use `tr_format!` with complete templates for both languages. Errors and screen statuses are translated when rendered, so existing messages update after a language change.
The web `labels` dictionary in `src/local_web/web/app.js` contains both locales.
The browser language selects Russian or English before pairing; after pairing,
the desktop application supplies the language.

```bash
cargo build          # debug build
cargo run            # run the application
cargo build --release
```

To build and test the optional local web access module:

```bash
cargo build --features local-web
cargo test --features local-web
cargo clippy --features local-web --all-targets -- -D warnings
```

The ordinary build without `--features local-web` excludes the listener, web
assets and QR generator. There is no separate frontend build: HTML, CSS and JS
are embedded from `src/local_web/web/`. Cargo builds `minimum` by default;
release scripts build both `minimum` and `local-web` unless a variant is selected.

For `cargo build`, `cargo run` and `cargo test`, Cargo preserves line numbers in nh-rs for stack traces and disables dependency debug information. If local variables are needed in a debugger, temporarily change `debug = "line-tables-only"` to `debug = 2` in `[profile.dev]`. To debug dependencies too, remove the `[profile.dev.package."*"]` override. Cargo recompiles affected packages after a profile change.

Dev and test builds use `opt-level = 2` for seven image decoding and pixel conversion crates, and `3` for `fast_image_resize`. Pages load faster during development, but stepping through these crates is harder. To debug one of them, temporarily remove its `opt-level` override and enable debug information. Overflow checks and `debug_assertions` remain enabled. Check transitive package names in `Cargo.toml` when updating `image`. See the [profile comparison](AUDIT-1.8.1.md#5-сборка-и-проверка-приложения) (Russian).

JPEG, PNG, GIF and WebP are explicitly enabled in `image`. GPUI adds its own formats, but the AVIF encoder (`ravif` and `rav1e`) is no longer compiled. To see build time per package, use `cargo build --locked --timings`; the report is written to `target/cargo-timings/cargo-timing.html`. See the [clean-build comparison](BUILD_BENCHMARK_EN.md).

`fast_image_resize` uses `only_u8x4`: `ImageLoader` converts pages to RGBA8 before calling `resize_to_width`. Review this feature before changing input or output pixel types. See the [measurements and pixel comparison](AUDIT-1.8.1.md#уменьшение-страниц-rgba8) (Russian).

Jiff 1.x resolves the system time zone and its offset at publication or comment time. Named zones use `tzdata` on Linux and `tzdb-bundle-platform` on Windows. Tests cover fixed offsets and five named zones.
See the [comparison with Jiff and instructions for reproducing it](AUDIT-1.8.1.md#оценка-замены-chrono) (Russian).

Check the target platform and `build.rs` when reviewing dependencies. The Windows build uses `embed-resource` to compile application resources, even though `cargo machete --with-metadata` flags it as unused. Both Linux editions of 1.8.2 use `zbus` 5.19.2 and 6.10.0 and `zvariant` 5.15.2. The `zbus` 4.4.0 entry in `Cargo.lock` comes from the inactive `secret-service` dependency. When updating, check the [active graphs and preliminary RustSec advisories](AUDIT-1.8.1.md#финальная-проверка-linux) (Russian).

Environment variables:

- `NH_RS_MOCK_API=1` or `true` — use `MockMangaApi` for API calls. To test images offline, also point `NH_RS_IMAGE_HOSTS` and `NH_RS_PREVIEW_HOSTS` at your own test server or populate an isolated cache;
- `NH_RS_API_BASE_URL` — override the API base URL;
- `NH_RS_IMAGE_HOSTS` — comma-separated image mirrors (by default `https://i1..i4.nhentai.net`), useful for tests and network-free development such as a local mock server.
- `NH_RS_PREVIEW_HOSTS` — separate mirror list for covers and thumbnails. If only `NH_RS_IMAGE_HOSTS` is set, previews use the same list.

## Checks

Run these before every commit:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo tree -d        # there must be no duplicate gpui versions
```

### Dependency licenses

[deny.toml](../deny.toml) lists accepted SPDX expressions. With the Cargo cache and advisory database populated, run these checks with `cargo-deny` 0.22.3:

```bash
cargo deny --frozen check
cargo deny --frozen --features local-web check
```

Use `--locked` in place of `--frozen` to refresh data. The main checks cover all targets, including build and test dependencies. Adding `--target` limits the graph and may flag unused exceptions for other targets.

When upgrading, review package manifests and license files. An `OR` expression requires one permitted option; `AND` requires all parts. MPL and CDLA permissions apply to exact versions. Before distribution, separately check required notices, license texts and source availability. [Rationale and checks](AUDIT-1.8.1.md#проверка-лицензий) (Russian).

## Tests

Use `sidebar_app` from `src/ui/shelf.rs` for sidebar tests. It supplies `AppView::with_resources` with a mock API, session storage, a loader without a disk cache, empty history and no offline directory. The normal `AppView::new` reads the profile and may fetch a preview of the last gallery. A wakeup from a Tokio worker violates GPUI test scheduler requirements. Startup checks still require a separate test account.

For experiments with local settings on Linux, set isolated `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME` before starting Cargo. Give each source copy a separate `--target-dir`: copies with the same package name and version can reuse another copy's test executable. For UI checks, use a separate `HOME` and test `settings.toml` with `secret_backend = "session"`, and disable access to the user's D-Bus session. `NH_RS_MOCK_API` does not isolate settings or the system credential store.

Development dependencies are `wiremock` (mock HTTP server), `tokio` (the runtime for `#[tokio::test]`; wiremock requires a Tokio context), and `gpui` with the `test-support` feature (`TestAppContext` and `#[gpui::test]` for headless UI tests). Tests and fixtures never contain real keys; they use deliberately fake strings such as `MOCK_API_KEY`, `TEST_KEY` and `FAKE_KEY`.

What is covered:

| Module | Tests |
| --- | --- |
| `api::client` | wiremock: 200 / 401 / 403 / 429 with and without `Retry-After`, timeout, connection failure, malformed JSON, 400, 422; one 429 retry when `Retry-After` ≤ 5 seconds; catalog envelope and request parameters, search (`/search`, without `per_page`), details, popular bare array, random and token bucket refusal when empty |
| `api::models` | serde: pagination envelope, bare array, tolerance of missing fields, live details shape and `display_title` fallbacks |
| `api::mock` | mock pagination, details, search, random and key validation; `set_unauthorized` hook for 401/403 content responses and lazy validation in stage 6 |
| `api`, `secrets` | leakage checks: the key does not appear in `Debug`/`Display` for models or errors |
| `secrets::passphrase_file` | age round trip, wrong passphrase, minimum length, mode 0600, no plaintext key, deletion |
| `settings` | serde round trip, defaults, atomic writes and `ThemeSetting` (dark by default) |
| `ui::library` | delegate state after page loading, page boundaries, page-number input and current-page `gallery_at`; `key_rejected` is raised only for `Unauthorized` |
| `ui::input` | common single-line-field focus handling: Enter and outside clicks remove focus |
| `ui::scale` | theme and computed element sizes change at 100/125/150% |
| `ui::theme` | dark/light palettes match §9; `for_setting` selects the requested palette |
| `images::cache` | memory round trip, byte eviction, replacement without double-counting, SHA-256 filename and disk round trip |
| `images` | wiremock decoding, memory cache without another request, disk loading without network, mirror rotation on 5xx, 404, malformed bytes, downscaling; `load_raw` for original bytes; deterministic `page_url` and mirror distribution unit tests |
| `export` | CBZ round trip, filename sanitization, entry names, replacement without leftovers, cleanup after interrupted export, closed state, empty archive and error messages |
| `store` | bookmark/history round trip, history limit and deduplication, `last_page_for`, followed-tag toggle round trip, tag-ID deduplication, removal no-op and corrupt file → empty list |
| `ui::followed` | `tag_selected`/`back` take flags are consumed once; empty state; type labels; storage-entry-to-`Tag` conversion |
| `ui::reader` | placeholder height from `PageInfo`, including zero-size fallback; headless `TestAppContext` tests render from disk cache and load over wiremock, covering the `Compat` regression |

Run the entire suite with `cargo test`. Account requests use wiremock; portable-file extraction and replacement use temporary directories. Portable ZIP reading uses `zip` with Deflate through `flate2`/`zlib-rs`; temporary files use `tempfile` on both platforms.

### Native Windows review for 1.8.1

Use x64 Developer PowerShell in a separate Windows test account. The [agent instructions](AUDIT-WINDOWS-1.8.1.md) (Russian) cover prerequisites, the [audit script](../packaging/windows/audit-1.8.1.ps1) and manual checks. Automated results are saved to `target\audit-181\windows-*\summary.txt`. Overriding `APPDATA` alone does not isolate Windows Known Folders or Credential Manager.

### Checking Windows branches without a Windows machine

Code behind `cfg(target_os)` must compile on both operating systems. On a Linux machine without a Windows toolchain:

- `cargo check --target x86_64-pc-windows-gnu` requires `mingw-w64-gcc`, which is not included in the default Arch/Ubuntu packages;
- the alternative is a manual review: every match over cfg-dependent types (`SecretBackend`) must be exhaustive on each OS, using the `#[cfg(target_os = "linux")]` / `#[cfg(not(target_os = "linux"))]` pair.

Record the actual result in `PROGRESS.md`; write “not checked on Windows” when the toolchain is unavailable.

## GPUI versions

GPUI is below 1.0 and breaks its API between versions, so crates are pinned exactly (`=x.y.z`). Upgrade `gpui` and `gpui_platform` only as a pair.

| Crate | Version | Note |
| --- | --- | --- |
| `gpui` | `=0.3.0` | core; upgraded strictly with `gpui_platform` |
| `gpui_platform` | `=0.3.0` | Linux/Windows targets; features `font-kit, wayland, runtime_shaders, x11` |
| `gpui-component` | `=1.0.0` | longbridge/gpui-kit; requires `gpui = 0.3.0` with `gpui-pre` |
| `gpui-kit-assets` | `=1.0.0` | bundled Lucide icons; required by icon components |

The versions were confirmed during the stage 1 spike: `gpui-component` 1.0.0 pins `gpui = "=0.3.0"` in Cargo.toml, and its dev dependencies use `gpui_platform` 0.3.0 with the same features. `cargo tree -d` shows only one GPUI version, 0.3.0.

Rules for `gpui-component`:

- Call `ui::theme::init_components(cx)` at startup; it selects fonts and calls `gpui_component::init(cx)` once before widgets are created.
- The window root must be `Root` from `gpui_component::Root`: `cx.new(|cx| Root::new(view, window, cx))`.
- Create the application as `gpui_platform::application().with_assets(ui::Assets)`. `ui::Assets` combines default component icons, such as the masked-input eye, with the additional gallery action icons.

After any dependency change, run `cargo tree -d`; there must be no duplicate GPUI version. Ask the user if the GPUI ecosystem versions conflict.

Tray menu icons use the same `resvg` 0.49 as GPUI. The SVG outlines in `src/desktop/tray.rs` render to PNG for Linux and RGBA for Windows.

## Adding an API endpoint

1. Describe the response model in `src/api/models.rs` with serde.
2. Add a method to the `MangaApi` trait (`src/api/mod.rs`) and implement it in `src/api/client.rs`.
3. Update `MockMangaApi` and add wiremock integration tests.
4. Synchronize `docs/API.md` and `docs/API_EN.md`.

## Adding a UI screen

1. Create a module under `src/ui/`.
2. Keep screen state in an entity; change it only through `cx.spawn` + `entity.update(...)`.
3. Run blocking operations (keyring, age, decoding) in the background executor; wrap reqwest futures in `async_compat::Compat` (see `docs/ARCHITECTURE_EN.md`).

**GPUI 0.3 patterns**

- Spawn uses an **async closure**: `cx.spawn(async move |this, cx| { ... }).detach()`, never a closure returning an async block. Captures must be `'static`; do not capture `&mut Window` (copy needed data before spawning).
- Input fields (`InputState::new(window, cx)`) require `&mut Window`; create them lazily in `Render::render` so the screen constructor is window-independent and entities can be recreated, for example after changing the storage backend.
- Connect screens with `cx.observe(&entity, handler).detach()` in the root-view constructor. The handler receives `&mut Root`, the entity and context. Mutate another entity with `entity.update(cx, ...)`, not `read(...)` followed by `take`.
- `gpui-component` buttons: `Button::primary()` requires `use gpui_component::button::ButtonVariants as _;`; `Button::disabled()` requires `use gpui_component::Disableable as _;`.
- The window root is `Root::new(view, window, cx)` from `gpui_component::Root`.

**`gpui-component` `List` patterns**

- Items use `gpui_component::list::ListItem`; `IndexPath` is `gpui_component::IndexPath`; `v_flex`/`h_flex` are re-exported by `gpui_component`.
- Create a list with `ListState::new(delegate, window, cx)` lazily in `render`; `.searchable(true)` adds the built-in search field and `.selectable(true)` enables selection. Render it with `gpui_component::list::List::new(&state)`.
- Every list item must have the same height (`.h(ROW_HEIGHT)`). The delegate implements `items_count`, `render_item(IndexPath, ...)`, `perform_search(&str, ...) -> Task<()>`, `set_selected_index` and `item_accessibility_label`.
- Subscribe to list events with `cx.subscribe(&list_entity, handler)`. The handler has `(this, Entity<ListState<D>>, &ListEvent, &mut Context<Self>)` — four arguments and no `&mut Window`.
- Access the delegate with `list_state.delegate()` or `delegate_mut()`.
- In test modules, avoid `use super::*` when the parent imports GPUI: `#[test]` macros can hit the recursion limit. Import only the required items, such as `use super::GalleryDelegate;`.

**Reader and image patterns**

- The virtualized page list uses native `gpui::list`, not `gpui-component::List`: `ListState::new(count, ListAlignment::Top, overdraw)` and a renderer `(ix, &mut Window, &mut App) -> AnyElement`. Scrolling uses `list_state.set_scroll_handler(...)`; `ListScrollEvent.visible_range` supplies visible indexes for preloading.
- Every list item has a fixed height. The placeholder height is derived from `PageInfo.width/height` multiplied by viewport width (`placeholder_height` in `ui/reader.rs`); the image is `img(Arc<RenderImage>)` in a box of the same height with `ObjectFit::Contain` by default.
- `ImageLoaderHandle` is an `Arc<ImageLoader>`, one per application in `AppView`, so the cache survives screen recreation. Blocking work runs in `cx.background_executor().spawn(async { ... })`; the result uses `weak.update(cx, ...)`. Keep tasks in `ReaderView::loading` so releasing the reader cancels pending work. Avoid `detach` for these tasks.
- `ImageLoader::for_tests(hosts, limit, disk_dir)` avoids mutating the environment; `std::env::set_var` is unsafe in edition 2024 and races parallel tests. Mirror hosts are wiremock server URLs.
- Use `tokio::sync::Semaphore`. The app requests `sync` and `time`; `local-web` adds `rt`, `net` and `macros`. Tests use `rt-multi-thread` (includes `rt`), `macros`, `net` and `io-util` for socket reads and writes.
- `images::cache::MemoryCache` limits both bytes and entry count in the FIFO. Moka indexes weak references. Check the FIFO and `Weak::upgrade()` immediately after `insert` in tests because `moka::entry_count()` updates asynchronously.
- `AppView::open_reader` passes a `Settings` snapshot to `ReaderView::new`. Pass settings directly in reader tests. Use explicit temporary file paths for write benchmarks and a separate `--target-dir` for instrumented project copies. Isolate `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_CACHE_HOME` on Linux before starting Cargo and child processes.

**Headless UI tests**

- `#[gpui::test]` creates a headless window and injects `&mut TestAppContext`. `cx.add_window_view(|_window, cx| View::new(...))` returns an entity and `VisualTestContext`; `cx.run_until_parked()` waits for background tasks. Spawning inside a constructor is safe because the entity is registered before construction ends.
- First call `cx.update(gpui_component::init)`; otherwise components panic with “no state of type Theme exists.”
- `VisualTestContext::update` takes two arguments, `(|_, app| ...)` (window + app); `TestAppContext::update` takes one, `(|app| ...)`.
- For real wiremock I/O under `#[gpui::test]`, keep a multithreaded Tokio runtime alive until the test ends (`mem::forget` prevents reqwest’s connection pool from dropping it). Call `cx.executor().allow_parking()` so the test scheduler accepts wakeups from real I/O threads.
- The `Compat` regression is covered by `reader_loads_pages_over_network`; removing `async_compat::Compat::new` makes it fail with “there is no reactor running.”

**Theme and key lifecycle patterns**

- Do not hard-code colors; read the palette in `render` through `crate::ui::theme::current_palette(cx)` (roles from §9 of `AGENTS.md`).
- Theme changes do not recreate screens: `AppView::apply_theme` writes `settings.toml`, calls `set_palette` and `gpui_component::Theme::change(ThemeMode, None, cx)`, which redraws all windows. `ThemeMode` in gpui-component 1.0.0 contains only `Light` and `Dark`.
- Types passed to `App::set_global`/`try_global` must implement `gpui::Global` and be `'static`; implement it explicitly, for example `impl gpui::Global for Palette {}`.
- Screen actions use flags plus `cx.observe` in `AppView` (take/notify), as used by Settings, key change and logout. Blocking key deletion runs in `cx.background_executor().spawn`.
- Lazy key validation: content screens raise `key_rejected` for `ApiError::Unauthorized`; `AppView` deletes the key in the background and returns to onboarding with a notice. Tests use `MockMangaApi::set_unauthorized(true)`.
- Mouse side buttons arrive at the root as `MouseButton::Navigate(NavigationDirection::Back/Forward)` and change the two `AppView` history stacks.
- `ui::scale` updates `gpui_component::Theme::font_size`; Root applies `rem` during rendering and computed sizes use `ui::scale::scaled_px`. The scale is applied again to the new theme after a theme change.
- `ui::input` provides common focus handling: Enter after normal processing removes focus, and a left click outside the active field hides the cursor and outline. Search and validation still process Enter.

## Release artifacts (section 10 of `AGENTS.md`, stage 10)

The complete [Flatpak](../BUILD_EN.md#flatpak) and [WiX MSI](../BUILD_EN.md#msi) examples are in [BUILD_EN.md](../BUILD_EN.md).

The release profile is set in `Cargo.toml` (`lto = "fat"`, `opt-level = 3`, `codegen-units = 1`, `strip = true`). Full LTO reduces executable size at the cost of longer final compilation. Run all commands from the repository root.

### Common release step

The application version comes from `Cargo.toml`. For a new release, synchronize `Cargo.lock` and AppStream metadata. The Windows build script passes the version to NSIS and WiX. Add `## [version] - YYYY-MM-DD` to both `CHANGELOG.md` and `CHANGELOG_EN.md` with `###` headings and one bullet per line. Settings embeds the section in the selected language. Update checks compare versions using SemVer. Tags, filenames and asset metadata are described in [Publishing on GitHub](../BUILD_EN.md#publishing-on-github).

Both scripts write versioned files to `dist/` at the repository root. Each selected format is built in both editions by default. Select one with `--minimum` or `--local-web` on Linux, or `-Minimum` or `-LocalWeb` on Windows. Select only formats whose tools are installed (see [BUILD_EN.md](../BUILD_EN.md)).

```bash
bash packaging/build-linux.sh bin zip deb appimage flatpak
```

```powershell
.\packaging\windows\build.bat -Zip -Nsis -Msi
```

`packaging/windows/build.bat` locates Visual Studio Build Tools with `vswhere.exe`, loads the x64 MSVC environment with `VsDevCmd.bat` and checks for `link.exe` before starting the PowerShell builder. This allows builds from ordinary PowerShell; running `build.ps1` directly requires Developer PowerShell for Visual Studio.

macOS artifacts are built by `packaging/build-macos.sh` (on macOS or in the CI
`package` job): release builds for both darwin targets, a universal binary via
`lipo` (the `lipo -archs` check expects «arm64 x86_64»), an `.app` bundle with
the icon from `assets/logo.png` (sips/iconutil) and `Info.plist` from
`packaging/macos/Info.plist`, ad-hoc signing (`codesign --sign -`), and a `.dmg`
via `hdiutil` (UDZO, «Applications» symlink). The result is
`dist/nh-rs-<version>-macos-universal.dmg`. The build is core-only
(`--no-default-features`, without `local-web`). The signature is not
certified by Apple: users need the Gatekeeper workaround (see
[USER_GUIDE_EN.md](USER_GUIDE_EN.md)).

For [DEB](../BUILD_EN.md#deb), Arch uses Docker with Debian 13 amd64 and Debian/Ubuntu uses local `dpkg-dev`. `deb-docker` and `deb-native` explicitly select the mode. Both builds check `Depends` before moving the package to `dist/`. The container cache is `target/deb-docker/`, separate from the Arch host. For [AppImage](../BUILD_EN.md#appimage), missing `linuxdeploy` is downloaded with curl to `target/appimage-tools/`.

## Common problems

- **fontconfig/wayland/xkbcommon is missing during build:** install the development packages for your distribution from System dependencies.
- **gpui/gpui-component version conflict:** compare the `gpui-component` Cargo.toml with the selected `gpui` version; ask the user if the conflict cannot be resolved.
- **Linux keyring returns an error:** Secret Service (GNOME Keyring/KWallet) or D-Bus is not running; see `docs/SECURITY_EN.md`.
- **The app does not open on macOS (Gatekeeper):** the build is not certified by Apple: open it via the context menu ("Open") or run `xattr -dr com.apple.quarantine /Applications/nh-rs.app`; see [USER_GUIDE_EN.md](USER_GUIDE_EN.md).
- **Linux tray is unavailable:** the user's D-Bus session needs a panel supporting StatusNotifierItem/AppIndicator. `ksni` does not need GTK or libappindicator. Flatpak login startup requires the Background portal; the `local-web` tray clipboard on Wayland requires compositor support for data control.

## Installing the latest Linux release

`bash packaging/install-linux.sh` loads GitHub Releases metadata and offers DEB, AppImage, portable ZIP or Flatpak. Set `NH_RS_REPO=owner/repo` for another repository. The script needs curl and Python 3; DEB/ZIP need `sudo` to install runtime libraries, and Flatpak requires the Flatpak CLI. Debian and Ubuntu use APT packages for XCB, xkbcommon, D-Bus, GLib, Vulkan, fontconfig and Wayland; DEB dependencies are also declared in package metadata. Arch Linux, Manjaro and EndeavourOS use the matching pacman packages. Other distributions are not yet supported automatically by the installer. ZIP paths are checked before extraction. AppImage and ZIP receive separate `.desktop` shortcuts under `$XDG_DATA_HOME/applications` (by default `~/.local/share/applications`) with absolute launch paths, and the icon from `assets/` is installed when available. DEB and Flatpak provide their own shortcuts.
## Connection and proxy tests

`reqwest 0.12` uses `rustls-tls`, `json`, and `socks`; Windows and macOS also enable `system-proxy`. `uuid` creates separate keyring credential IDs. Connection tests use local proxies without contacting nhentai. Use `NH_RS_MOCK_API=1` to exercise the UI without live service content.

Use `reqwest::header::HeaderValue` and `hyper::Request` for the API client and local server respectively. `http` remains a transitive dependency. `local-web` explicitly requests `base64/alloc` for `Engine::encode`. See the [dependency review](AUDIT-1.8.1.md#3-зависимости-и-функции-cargo) (Russian).

On Linux, `gio` reads `org.gnome.system.proxy`. Desktop settings require the GSettings schema and access to the user's settings backend (usually dconf). If the schema is missing, proxy environment variables still work.

On macOS, the system HTTP/HTTPS proxy is provided by the `system-proxy` feature of `reqwest` (SCDynamicStore lookup); the `Route::System` route picks it up automatically, no changes to `src/network/` are needed. PAC and automatic discovery are not supported on macOS.
