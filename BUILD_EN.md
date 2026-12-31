# Manual nh-rs build

[Русская версия](BUILD.md)

> English translation of [BUILD.md](BUILD.md). This document is AI-assisted and may contain errors.

Instructions for **nh-rs**, x86-64 (macOS — universal: arm64 + x86_64). Example filenames use the source version 1.9.0. Scripts read the version from `Cargo.toml`. Build on [Linux](#linux), [Windows 10/11 x64](#windows) or macOS (natively or in CI). For personal use, see [Building for a specific CPU](#building-for-a-specific-cpu).

| Platform | Format | Additional requirements | Result |
| --- | --- | --- | --- |
| Linux | [Executable](#linux) | — | `dist/nh-rs-1.9.0-linux-x86_64.bin` |
| Linux | [Portable ZIP](#linux-zip) | Bash, Python 3 | `dist/nh-rs-1.9.0-linux-x86_64.zip` |
| Linux | [DEB](#deb) | Docker on Arch or native Debian/Ubuntu | `dist/nh-rs_1.9.0-1_amd64.deb` |
| Linux | [AppImage](#appimage) | curl, desktop-file-utils, file, binutils | `dist/nh-rs-1.9.0-x86_64.AppImage` |
| Linux | [Flatpak](#flatpak) | Flatpak, flatpak-builder, Freedesktop SDK and Rust | `dist/nh-rs-1.9.0-x86_64.flatpak` |
| Windows | [EXE](#windows) | — | `dist\nh-rs-1.9.0-windows-x64.exe` |
| Windows | [Portable ZIP](#windows-zip) | PowerShell, `Compress-Archive` | `dist\nh-rs-1.9.0-windows-x64.zip` |
| Windows | [NSIS installer](#nsis) | NSIS 3 | `dist\nh-rs-1.9.0-setup-x64.exe` |
| Windows | [MSI](#msi) | .NET SDK, WiX Toolset | `dist\nh-rs-1.9.0-x64.msi` |
| macOS | [Universal `.dmg`](#macos) | macOS (Xcode CLT) or CI (the **macOS** workflow) | `dist/nh-rs-1.9.0-macos-universal.dmg` |

The table lists standard-edition artifacts. The web-server edition uses the `nh-rs-local-web` prefix, for example `nh-rs-local-web-1.9.0-x86_64.AppImage` or `nh-rs-local-web_1.9.0-1_amd64.deb`. Packaged executables keep their `nh-rs` / `nh-rs.exe` names.

## Where builds are written

All finished files are saved in **`dist/` at the repository root**. After installing the dependencies from the relevant sections, several formats can be built with one command:

```bash
# Linux: executable and selected packages
bash packaging/build-linux.sh bin zip deb appimage flatpak
```

```powershell
# Windows: EXE and selected packages; the MSVC environment is loaded automatically
.\packaging\windows\build.bat -Zip -Nsis -Msi
```

Without an edition flag, each selected format is built in both editions. When no formats are selected, only the executables are built. To build one edition, pass `--minimum` or `--local-web` on Linux, or `-Minimum` or `-LocalWeb` on Windows. For example:

```bash
bash packaging/build-linux.sh --local-web zip appimage
```

```powershell
.\packaging\windows\build.bat -Minimum -Zip
```

Files are written to `dist/`. Running `cargo build` directly still builds without `local-web` by default. Flatpak uses the `stable` branch for the standard edition and `local-web` for the web edition. The two DEB variants replace one another.

### Repeated builds

Both editions use the same Cargo directory, `target/`, on each OS. When switching editions, Cargo reuses compatible dependencies and compiles components that need different features. The last build occupies `target/release/`. Finished files for both editions have distinct names in `dist/`.

For example, run `bash packaging/build-linux.sh --minimum bin` followed by `bash packaging/build-linux.sh --minimum zip`. If the sources and build settings match, Cargo reuses the executable and the script creates a new ZIP. The same applies to EXE, ZIP, NSIS and MSI on Windows. Native DEB packaging shares the local Linux Cargo directory.

Each target OS requires its own executable. Debian in Docker keeps its cache in `target/deb-docker/`. Flatpak uses separate SDK caches in `target/flatpak-minimum/` and `target/flatpak-local-web/`. The builder skips compilation when the sources, dependencies, manifest and SDK match. Source changes trigger a module rebuild. Flatpak packaging also requires `flock` (util-linux), GNU tar and `sha256sum` (coreutils).

## Sources and general requirements

1. Install Git or unpack the source archive. If the project already exists, open a terminal in the directory containing `Cargo.toml` and skip cloning.
2. Internet access is required for the first dependency download. An API key is not needed to build or test. Do not include `.env` files or personal settings in packages.
3. For builds outside Docker, install current **Rust stable** through [rustup](https://rustup.rs/). The project uses edition 2024; Rust and Cargo 1.100.0 were used on Linux. Cargo installs crates, including GPUI, according to [Cargo.lock](Cargo.lock).

Keep [build.rs](build.rs) next to `Cargo.toml`; Cargo runs it before compiling the package. Only Windows builds embed the icon into the EXE. The scripts under `packaging/` create installers and archives.

```sh
git clone https://github.com/nh-rust/nh-rs.git
cd nh-rs
```

Run all following commands **from the repository root**. Examples use the default `target/` directory, without `CARGO_TARGET_DIR` or `--target`. Use `--locked` so Cargo does not change dependency versions. When changing the project version, synchronize `Cargo.toml`, `Cargo.lock`, both [changelogs](CHANGELOG_EN.md), the README badges, and the [AppStream metadata](assets/io.github.skadi_project.nh_rs.metainfo.xml). The Windows build script supplies NSIS's `APP_VERSION` from Cargo metadata.

## Linux

Commands use Bash. **If Arch only needs a [DEB](#deb), go directly to the Docker instructions:** Rust and GPUI libraries are installed in the image. For native builds, install packages for **one distribution**. For [Flatpak](#flatpak), native installation can be skipped because compilation takes place inside the SDK; the host still needs Git, Bash, Cargo and Flatpak.

**Debian / Ubuntu**

```bash
sudo apt update
sudo apt install git curl ca-certificates build-essential pkg-config \
  libfontconfig-dev libfreetype-dev libwayland-dev libxcb1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libdbus-1-dev libvulkan1 \
  libglib2.0-dev gsettings-desktop-schemas dconf-gsettings-backend
```

**Fedora**

```bash
sudo dnf install git curl ca-certificates gcc gcc-c++ make pkgconf-pkg-config \
  fontconfig-devel freetype-devel wayland-devel libxcb-devel \
  libxkbcommon-devel libxkbcommon-x11-devel dbus-devel vulkan-loader \
  glib2-devel gsettings-desktop-schemas dconf
```

**Arch Linux**

```bash
sudo pacman -Syu --needed git curl ca-certificates base-devel pkgconf \
  fontconfig freetype2 wayland libxcb libxkbcommon libxkbcommon-x11 dbus vulkan-icd-loader \
  glib2-devel gsettings-system-schemas dconf
```

If Rust is not installed, install it as a normal user:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

Build the release and set the version used by packaging commands. Run these commands in the same terminal. Rebuild before packaging after changing the sources.

```bash
rustup update stable
rustup override set stable
rustc --version
cargo --version
pkg-config --modversion dbus-1 fontconfig gio-2.0 xkbcommon xkbcommon-x11 wayland-client xcb
bash packaging/build-linux.sh bin
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
ldd "dist/nh-rs-${VERSION}-linux-x86_64.bin"
```

**Run:** `./dist/nh-rs-1.9.0-linux-x86_64.bin`. `ldd` must not report `not found`. The window needs X11 or Wayland and a working Vulkan graphics driver; the loader alone is not enough. System key storage needs a D-Bus session bus and Secret Service such as GNOME Keyring or KWallet. Folder selection needs `xdg-desktop-portal` with a suitable backend. HTTP uses rustls and does not require OpenSSL headers.

### `.desktop` shortcut

`bash packaging/install-linux.sh` asks for an edition first (Enter selects `local-web`), then for a format. Both editions keep the existing names: `nh-rs` for DEB, Flatpak and ZIP, and `nh-rs.AppImage` for the installed AppImage. AppImage and ZIP get shortcuts automatically; DEB and Flatpak provide them in their packages. If both user Flatpak branches are installed, `bash packaging/uninstall-linux.sh` asks which one to remove. The commands below are for manually adding a `dist/` build to the application menu.

Install `desktop-file-utils` with `apt`, `dnf` or `pacman`, then run from the repository root:

```bash
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
SOURCE="dist/nh-rs-${VERSION}-linux-x86_64.bin"
BIN="$HOME/.local/bin/nh-rs"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON="$DATA/icons/hicolor/512x512/apps/io.github.skadi_project.nh_rs.png"
APPS="$DATA/applications"

install -Dm755 "$SOURCE" "$BIN"
install -Dm644 assets/logo.png "$ICON"
desktop-file-install --dir="$APPS" \
  --set-key=Exec --set-value="\"$BIN\"" \
  assets/io.github.skadi_project.nh_rs.desktop
desktop-file-validate "$APPS/io.github.skadi_project.nh_rs.desktop"
update-desktop-database "$APPS"
```

These commands create `~/.local/share/applications/io.github.skadi_project.nh_rs.desktop` or the equivalent file under `$XDG_DATA_HOME/applications`, using the [project template](assets/io.github.skadi_project.nh_rs.desktop). If validation succeeds, find **nh-rs** in the application menu. The shortcut launches the local copy without a terminal and remains valid after moving the project directory.

To register an **AppImage** manually, set `SOURCE="dist/nh-rs-${VERSION}-x86_64.AppImage"` and `BIN="$HOME/.local/bin/nh-rs.AppImage"` before copying. The uninstall script will recognize that installation and its shortcut. Close the application and repeat the commands with the new version to update it.

### Linux ZIP

Install `python3` with `apt` or `dnf`; on Arch use the `python` package. [make-zip.sh](packaging/make-zip.sh) uses the standard `zipfile` module, reads the version from Cargo.toml and packages the executable, `LICENSE`, `README.md`, `README_EN.md`, and the portable-install marker. Windows ZIP, NSIS and MSI also include both READMEs.

```bash
bash packaging/build-linux.sh zip
python3 -m zipfile -t "dist/nh-rs-${VERSION}-linux-x86_64.zip"
```

Unpack the archive and run `nh-rs`. If the unpacker did not preserve permissions, run `chmod +x nh-rs`. System libraries are not included in the ZIP. For distribution across several distributions, build on the oldest supported environment with a compatible glibc.

Keep `nh-rs-portable.txt` next to `nh-rs` (or `nh-rs.exe` in the Windows ZIP); the application uses this file to recognize a portable installation for built-in updates. For publication, use the artifact names in the table and the standard GitHub Releases `digest` field. Built-in updates replace only the application; additional files and settings stay in their own directories.

### DEB

`bash packaging/build-linux.sh deb` selects automatically: on Arch and systems without `/etc/debian_version`, it uses Docker with **Debian 13 (trixie), amd64**; on Debian/Ubuntu it builds natively. Use `deb-docker` or `deb-native` to select explicitly. Package metadata is in `[package.metadata.deb]` in [Cargo.toml](Cargo.toml).

#### Arch Linux → Debian through Docker

Install Docker and start the service. `docker-buildx` is needed for the modern BuildKit builder. If Docker prints `DEPRECATED: The legacy builder is deprecated`, install `docker-buildx` with:

```bash
sudo pacman -Syu --needed docker docker-buildx
sudo systemctl enable --now docker.service
docker info
```

`docker info` must work as your user. If the socket is inaccessible, configure [Docker access on Arch](https://wiki.archlinux.org/title/Docker) and log in again. Run the script without `sudo` from the repository root:

```bash
bash packaging/build-linux.sh deb
```

To build all four formats with one command, also install native, ZIP and AppImage dependencies, then run:

```bash
bash packaging/build-linux.sh bin zip appimage deb
```

[build-deb.sh](packaging/build-deb.sh) creates the `nh-rs-deb:trixie-amd64` image from the [Dockerfile](packaging/debian/Dockerfile). Inside the container, Rust compiles for Debian and `cargo-deb` creates the package; `dpkg-shlibdeps` determines dependencies. The Arch binary is not used. Copies of sources, resources and package files are passed into the container; `.env`, `.git` and the host home directory are not mounted.

The first run downloads the image and dependencies. Later runs use the Docker cache and `target/deb-docker/` for Cargo and Debian objects. The temporary container is removed after completion. The package is moved to `dist/` only after architecture, name and dependency checks. If the build fails, the previous file of the same version is kept.

On Arch, inspect the resulting package without installing `dpkg` on the host:

```bash
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
docker run --rm --network none -v "$PWD/dist:/packages:ro" debian:trixie-slim \
  dpkg-deb -f "/packages/nh-rs_${VERSION}-1_amd64.deb" Package Version Architecture Depends
```

#### Native Debian/Ubuntu build

After installing [Linux system libraries and Rust](#linux), add packaging tools:

```bash
sudo apt install dpkg-dev liblzma-dev xz-utils
cargo install cargo-deb --version 3.8.0 --locked
command -v dpkg-shlibdeps
bash packaging/build-linux.sh deb-native
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
DEB="dist/nh-rs_${VERSION}-1_amd64.deb"
dpkg-deb -f "$DEB" Package Version Architecture Depends
dpkg-deb -c "$DEB"
```

Check the binary under `/usr/bin`, and the shortcut and icon under `/usr/share`. Install on Debian with `sudo apt install "./$DEB"`.

### AppImage

Additional requirements are `curl`, `file`, `binutils` and `desktop-file-utils`. On Arch:

```bash
sudo pacman -Syu --needed curl file binutils desktop-file-utils
```

The script searches for `linuxdeploy` in `target/appimage-tools/` and `PATH`. If absent, it downloads the [official linuxdeploy AppImage](https://github.com/linuxdeploy/linuxdeploy/releases) with its packaging plugin and saves it as `target/appimage-tools/linuxdeploy`. `appimagetool` does not need to be installed separately. The plugin may request a runtime from GitHub even when linuxdeploy is cached.

The script passes the desktop entry explicitly and places [AppStream metadata](assets/io.github.skadi_project.nh_rs.metainfo.xml) next to it in the package. AppImage uses the `.appdata.xml` suffix. Install the `appstream` package to validate with `appstreamcli`; when available, `appimagetool` also checks link availability.

```bash
bash packaging/build-linux.sh appimage
```

Run the file from `dist/`. Without FUSE 2, use `"./dist/nh-rs-${VERSION}-x86_64.AppImage" --appimage-extract-and-run`. The graphics driver and display server are provided by the system.

### Flatpak

This recipe creates a local `.flatpak` from the sources. It needs `flatpak` and `flatpak-builder` (packages with those names on Debian/Ubuntu, Fedora and Arch), plus Cargo on the host. The example uses branch **25.08** for all three Freedesktop components and local ID `io.github.skadi_project.nh_rs`.

```bash
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Platform//25.08 \
  org.freedesktop.Sdk//25.08 org.freedesktop.Sdk.Extension.rust-stable//25.08
```

The script prepares a separate source tree, downloads dependencies with `cargo vendor` and runs the [Flatpak manifest](packaging/nh-rs.flatpak.json) in the SDK without a network. From the shared AppStream description and desktop entry, `flatpak-builder` creates `share/app-info` with application data and icons. The artifact is created with `flatpak build-bundle`.

```bash
bash packaging/build-linux.sh flatpak
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
```

Install and inspect on a machine with Freedesktop Platform 25.08:

```bash
flatpak install --user "./dist/nh-rs-${VERSION}-x86_64.flatpak"
flatpak run io.github.skadi_project.nh_rs
```

For `local-web`, install `./dist/nh-rs-local-web-${VERSION}-x86_64.flatpak` and run `flatpak run io.github.skadi_project.nh_rs//local-web`. If both branches are installed, specify `//stable` or `//local-web` explicitly.

If the SDK Rust version is too old for Cargo.lock, update the Rust extension. When changing branches, use one branch consistently for Platform, SDK, extension and `runtime-version`. Flatpak data is separate from ordinary installations, under `~/.var/app/io.github.skadi_project.nh_rs/`.

## Windows

For a normal build, run `packaging\windows\build.bat` from standard PowerShell or `cmd.exe`; the script finds Visual Studio and loads the x64 MSVC environment. Run `build.ps1` directly only from **Developer PowerShell for VS** with x64 tools.

Install:

1. [Visual Studio Build Tools 2022](https://visualstudio.microsoft.com/downloads/) or Visual Studio 2022 with the **Desktop development with C++** workload, MSVC v143 for x64/x86 and the Windows 10 or 11 SDK. You need `link.exe`, the `rc.exe` resource compiler and the SDK `fxc.exe` shader compiler.
2. [Rustup](https://rustup.rs/) for Windows x64 with the MSVC profile and, when cloning, [Git for Windows](https://git-scm.com/download/win).
3. Open a new terminal in the repository root. Standard PowerShell 5.1, PowerShell 7 or `cmd.exe` is enough for release packaging; the script reads the version from Cargo.

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
rustup override set stable-x86_64-pc-windows-msvc
rustc -Vv
.\packaging\windows\build.bat
```

`build.bat` uses `vswhere.exe`, calls `VsDevCmd.bat -arch=amd64 -host_arch=amd64`, checks `link.exe` and passes all arguments to `build.ps1`. If it reports that `link.exe` is missing, add the C++ workload, MSVC v143 and the Windows SDK in Visual Studio Installer.

**Run:** `& .\dist\nh-rs-1.9.0-windows-x64.exe`. This is a GUI application and opens without a console from Explorer. The icon from [nh-rs.ico](assets/nh-rs.ico) is embedded in the EXE. If GPUI cannot find `fxc.exe`, locate it and set:

```powershell
$Fxc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $Fxc) { throw 'Install the Windows SDK with fxc.exe' }
$env:GPUI_FXC_PATH = $Fxc.FullName
```

Another PC may need the [Microsoft Visual C++ Redistributable x64](https://aka.ms/vs/17/release/vc_redist.x64.exe). From a developer terminal, inspect dependencies with `dumpbin /dependents .\dist\nh-rs-1.9.0-windows-x64.exe`. The key uses the built-in Windows Credential Manager.

### Windows ZIP

The script uses built-in `Compress-Archive`. The archive root contains `nh-rs.exe`, `LICENSE`, both READMEs, and `nh-rs-portable.txt`. No installation is required; settings are stored in the Windows profile.

```powershell
.\packaging\windows\build.bat -Zip
```

### NSIS

To install the latest published release interactively, run `.\packaging\windows\install.bat`. Choose an edition first (Enter selects `local-web`), then NSIS or MSI. A downloaded `.exe` or `.msi` already contains its edition. Both editions install `nh-rs.exe`.

Install [NSIS 3](https://nsis.sourceforge.io/Download) with Modern UI 2. The script looks for `makensis.exe` in the standard NSIS directory or `PATH`, passes the Cargo version to [nh-rs.nsis](packaging/windows/nh-rs.nsis) and writes the installer directly to `dist/`.

```powershell
.\packaging\windows\build.bat -Nsis
```

Open the installer from `dist` to inspect it. It installs for the current user under `%LOCALAPPDATA%\Programs\nh-rs`, creates shortcuts and an uninstall entry. The installer and uninstaller use `assets/nh-rs.ico`.

### MSI

This is an all-users installer. The default location is `Program Files\nh-rs`. Build requirements are [.NET SDK 10 x64](https://dotnet.microsoft.com/download/dotnet/10.0) and [WiX Toolset CLI 5.0.2](https://www.nuget.org/packages/wix/5.0.2). Install the tool in a local directory once; `--allow-roll-forward` permits newer .NET runtimes.

```powershell
dotnet tool install wix --version 5.0.2 --tool-path .\target\wix --allow-roll-forward
.\target\wix\wix.exe --version
```

On the first run, the script downloads `WixToolset.UI.wixext/5.0.2` from NuGet into the current user’s WiX cache. It creates the wizard RTF from `LICENSE` and passes the version from Cargo to [the WiX file](packaging/windows/nh-rs.wxs). Preserve the same `UpgradeCode` for future releases. MSI uses a three-part version without `v`, `-beta` or build metadata.

```powershell
.\packaging\windows\build.bat -Msi
```

Close the application and open the MSI. In the Russian-language wizard, accept the license, choose the directory and confirm the all-users installation with administrator rights. Start **nh-rs** from the Start menu. The new package replaces the previous MSI 1.0.0. Uninstall from **Settings → Apps → nh-rs → Uninstall**.

If the installer window disappears, run MSI with a log:

```powershell
$Msi = (Resolve-Path '.\dist\nh-rs-1.9.0-x64.msi').Path
$Log = Join-Path $env:TEMP 'nh-rs-install.log'
$ArgsMsi = '/i "{0}" /L*v "{1}" /norestart' -f $Msi, $Log
$Install = Start-Process msiexec.exe -ArgumentList $ArgsMsi -Wait -PassThru
$Install.ExitCode
$Log
```

Code `0` means success, `3010` means success with reboot required and `1602` means cancellation. For `1603`, find the first `Return value 3` in the log and inspect the message immediately before it.

## macOS

Beta support (core scope): a universal `.app` in a `.dmg`, macOS 12
Monterey minimum. The build is core-only — `--no-default-features` (without
`local-web`).

**Building.** Native only: on macOS with Xcode Command Line Tools, or in CI.
Cross builds from Linux/Windows are impractical — `ring` and `cc` need the
macOS SDK (M0 spike result, see [docs/plan.md](docs/plan.md)).

```bash
bash packaging/build-macos.sh   # result: dist/nh-rs-1.9.0-macos-universal.dmg
```

The script builds the release for `aarch64-apple-darwin` and
`x86_64-apple-darwin` (`--locked`), merges the binaries with `lipo` (the
`lipo -archs` check expects «arm64 x86_64»), assembles the `.app` (icon from
`assets/logo.png` via sips/iconutil, `Info.plist` from
`packaging/macos/Info.plist`), applies an ad-hoc signature
(`codesign --sign - --timestamp=none`) and creates the `.dmg` with `hdiutil`
(UDZO, «Applications» symlink).

**Getting the artifact from CI.** The **macOS** workflow
(`.github/workflows/macos.yml`) runs only manually (`workflow_dispatch`:
the Actions tab → the **macOS** workflow → «Run workflow»): push triggers
are deliberately disabled so the `package` job does not spend expensive
macOS LTO minutes on every push. The `check` job verifies both darwin
targets; the `package` job builds the `.dmg` and uploads it as the
`nh-rs-macos-universal` artifact (30-day retention). Download: the workflow
run page → **Artifacts** → `nh-rs-macos-universal`.

**Installation.** Open the `.dmg` and drag **nh-rs** to «Applications». The
build is not certified by Apple (no notarization, ad-hoc signature): on the
first launch Gatekeeper may block the window — open the app via its context
menu ("Open") or run this in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/nh-rs.app
```

## Building for a specific CPU

In 1.9.0 the default release profile uses `lto = "fat"` and `opt-level = 3`. For use on the build machine only, `-C target-cpu=native` also enables instructions supported by its processor. Speed gains depend on the workload. This executable can crash on another CPU or in a VM with different CPU features. Do not distribute it.

Install the dependencies for your OS. From the project root, use a shell without custom `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS`. The flag applies only to this build. The separate `target/native` directory keeps standard artifacts and `dist/` intact.

**Linux (Bash):**

```bash
RUSTFLAGS='-C target-cpu=native' cargo build --release --locked --target-dir target/native
```

**Windows (x64 Developer PowerShell with MSVC and Windows SDK):**

```powershell
$previous = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS = '-C target-cpu=native'
    cargo build --release --locked --target-dir target/native
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
} finally {
    $env:RUSTFLAGS = $previous
}
```

Output: `target/native/release/nh-rs` on Linux or `target\native\release\nh-rs.exe` on Windows. Append `--features local-web` to the `cargo build` command for the web edition. Both editions use the same filename, so save the first separately if needed. Use your platform's standard script for portable builds.

## Result checks

- Run `cargo test --locked` and `cargo test --locked --features local-web` on both platforms. The complete list and test descriptions are in [DEVELOPMENT_EN.md](docs/DEVELOPMENT_EN.md).
- Use a separate test account and follow the [isolation instructions](docs/DEVELOPMENT_EN.md#tests). Set `secret_backend = "session"` and point both `NH_RS_IMAGE_HOSTS` and `NH_RS_PREVIEW_HOSTS` at a local server with synthetic images. The mock API alone does not isolate storage or image requests. Pass the same variables to Flatpak with `--env`.
- Run the **file from the package** on the target system. For test data, set `export NH_RS_MOCK_API=1` in Bash or `$env:NH_RS_MOCK_API = '1'` in PowerShell. For Flatpak, use `flatpak run --env=NH_RS_MOCK_API=1 --env=NH_RS_IMAGE_HOSTS="${NH_RS_IMAGE_HOSTS:?}" --env=NH_RS_PREVIEW_HOSTS="${NH_RS_PREVIEW_HOSTS:?}" io.github.skadi_project.nh_rs`.
- Check the version at the bottom of Settings under About. For installers, also check a second launch and uninstall.
- In both editions, check the gallery buttons as the window narrows and verify the tray menu. In `local-web`, check one-time pairing, address persistence across restarts, and opening the QR page from a hidden window.
- Check onboarding: the logo, language switch before key entry and the system language offer when the saved choice differs. On a display above 60 Hz, check scrolling and record the OS, windowing system and FPS reading.

## Publishing on GitHub

The [changelog](CHANGELOG_EN.md#190---2026-12-31) and [AppStream metadata](assets/io.github.skadi_project.nh_rs.metainfo.xml) date the 1.9.0 release to December 31, 2026. 1.9.0 is a beta: besides the Linux and Windows artifacts it adds the universal macOS `.dmg`, which is built in CI. Build both editions from the same revision with the updated changelogs embedded in the app. The 1.8.1 audit hashes identify only binaries from that version.

1. Check the [license and notice requirements](docs/AUDIT-1.8.1.md#проверка-лицензий) and rerun the dependency checks. Verify package versions, embedded notes in both languages and the portable marker `nh-rs-portable.txt` in each ZIP.
2. Use tag `v1.9.0` for the approved revision. Prepare the release notes from the 1.9.0 section of the [changelog](CHANGELOG_EN.md) (`CHANGELOG.md` — Russian, `CHANGELOG_EN.md` — English). When copying the text to GitHub Releases, omit the relative language links. Upload both editions as separate assets using the filenames above and the macOS artifact `nh-rs-1.9.0-macos-universal.dmg` from CI (the **macOS** workflow, `package` job, `nh-rs-macos-universal` artifact). In-app updates require exact ZIP, AppImage and standalone BIN/EXE names and the corresponding `size` and `digest` (`sha256:…`) fields from the GitHub Releases API.
3. Publish the release. Because macOS support is a beta, mark the release as a pre-release («Set as a pre-release») or note it in the release notes. Confirm that the [latest release page](https://github.com/nh-rust/nh-rs/releases/latest) points to the correct version and that the Linux and Windows install scripts offer the expected downloads.

Do not publish `target/`, secrets, `*.age` files or screenshots containing real service content.
