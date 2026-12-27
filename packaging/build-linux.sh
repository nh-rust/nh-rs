#!/usr/bin/env bash
# Сборка одного или нескольких форматов в dist/ (Linux x86-64).
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $(uname -sm) != 'Linux x86_64' ]]; then
  echo 'Скрипт рассчитан на Linux x86-64.' >&2
  exit 1
fi
native=false
if [[ $# == 0 ]]; then native=true; fi
for format in "$@"; do
  case "$format" in
    bin|zip|appimage) native=true ;;
    deb|deb-docker|deb-native|flatpak) ;;
    *) echo 'Использование: bash packaging/build-linux.sh [bin] [zip] [deb|deb-docker|deb-native] [appimage] [flatpak]' >&2; exit 2 ;;
  esac
done

VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
DIST="$PWD/dist"
mkdir -p "$DIST" target
if [[ $native == true ]]; then
  cargo build --release --locked
  install -m755 target/release/nh-rs "$DIST/nh-rs-${VERSION}-linux-x86_64.bin"
fi

ensure_linuxdeploy() {
  local tools=$1 work=$2
  if command -v linuxdeploy >/dev/null; then return; fi
  if ! command -v curl >/dev/null; then
    echo 'Установите curl или добавьте linuxdeploy в PATH.' >&2
    return 1
  fi
  echo "Загружаю linuxdeploy в $tools/…"
  curl --fail --location --silent --show-error --retry 3 --connect-timeout 15 \
    --proto '=https' --proto-redir '=https' \
    https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage \
    -o "$work/linuxdeploy"
  chmod +x "$work/linuxdeploy"
  mv -f "$work/linuxdeploy" "$tools/linuxdeploy"
}

appimage() (
  set -euo pipefail
  tools="$PWD/target/appimage-tools"
  mkdir -p "$tools"
  export PATH="$tools:$PATH"
  export APPIMAGE_EXTRACT_AND_RUN=1 VERSION LINUXDEPLOY_OUTPUT_VERSION="$VERSION"
  work=$(mktemp -d "$PWD/target/appimage.XXXXXX")
  trap 'rm -rf -- "$work"' EXIT
  appdir="$work/nh-rs"
  if ! command -v desktop-file-validate >/dev/null; then
    echo 'Установите desktop-file-utils для проверки ярлыка AppImage.' >&2
    exit 1
  fi
  desktop-file-validate assets/io.github.skadi_project.nh_rs.desktop
  ensure_linuxdeploy "$tools" "$work"
  install -Dm755 target/release/nh-rs "$appdir/usr/bin/nh-rs"
  app_id=io.github.skadi_project.nh_rs
  install -m644 assets/io.github.skadi_project.nh_rs.desktop "$work/$app_id.desktop"
  # appimagetool looks for the desktop basename with the .appdata.xml suffix.
  install -Dm644 "assets/$app_id.metainfo.xml" "$appdir/usr/share/metainfo/$app_id.appdata.xml"
  install -Dm644 assets/logo.png "$appdir/usr/share/icons/hicolor/512x512/apps/$app_id.png"
  ln -s "usr/share/icons/hicolor/512x512/apps/$app_id.png" "$appdir/.DirIcon"
  cd "$work"
  linuxdeploy --appimage-extract-and-run --appdir nh-rs --desktop-file "$app_id.desktop" --output appimage
  install -m755 ./*.AppImage "$DIST/nh-rs-${VERSION}-x86_64.AppImage"
)

build_flatpak() (
  set -euo pipefail
  work=$(mktemp -d "$PWD/target/flatpak.XXXXXX")
  trap 'rm -rf -- "$work"' EXIT
  mkdir -p "$work/source/.cargo"
  cp -R Cargo.toml Cargo.lock build.rs CHANGELOG.md CHANGELOG_EN.md LICENSE README.md src assets "$work/source/"
  cp packaging/nh-rs.flatpak.json "$work/nh-rs.json"
  cd "$work/source"
  cargo vendor --locked vendor > .cargo/config.toml
  cd "$work"
  flatpak-builder --user --repo=repo build nh-rs.json
  flatpak build-bundle repo "$DIST/nh-rs-${VERSION}-x86_64.flatpak" \
    io.github.skadi_project.nh_rs stable
)

for format in "$@"; do
  case "$format" in
    zip) bash packaging/make-zip.sh ;;
    deb)
      if [[ -f /etc/debian_version ]]; then
        bash packaging/build-deb.sh native
      else
        bash packaging/build-deb.sh docker
      fi ;;
    deb-docker) bash packaging/build-deb.sh docker ;;
    deb-native) bash packaging/build-deb.sh native ;;
    appimage) appimage ;;
    flatpak) build_flatpak ;;
  esac
done
echo "Готово: $DIST/"
