#!/usr/bin/env bash
# Сборка одного или нескольких форматов в dist/ (Linux x86-64).
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $(uname -sm) != 'Linux x86_64' ]]; then
  echo 'Скрипт рассчитан на Linux x86-64.' >&2
  exit 1
fi
minimum=false
local_web=false
formats=()
for arg in "$@"; do
  case "$arg" in
    minimum|--minimum) minimum=true ;;
    local-web|--local-web) local_web=true ;;
    bin|zip|deb|deb-docker|deb-native|appimage|flatpak) formats+=("$arg") ;;
    *) echo 'Использование: bash packaging/build-linux.sh [--minimum] [--local-web] [bin] [zip] [deb|deb-docker|deb-native] [appimage] [flatpak]' >&2; exit 2 ;;
  esac
done
if [[ $minimum == false && $local_web == false ]]; then minimum=true; local_web=true; fi
if [[ ${#formats[@]} == 0 ]]; then formats=(bin); fi

VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
DIST="$PWD/dist"
mkdir -p "$DIST" target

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
  install -Dm755 "$binary" "$appdir/usr/bin/nh-rs"
  app_id=io.github.skadi_project.nh_rs
  install -m644 assets/io.github.skadi_project.nh_rs.desktop "$work/$app_id.desktop"
  # appimagetool looks for the desktop basename with the .appdata.xml suffix.
  install -Dm644 "assets/$app_id.metainfo.xml" "$appdir/usr/share/metainfo/$app_id.appdata.xml"
  install -Dm644 assets/logo.png "$appdir/usr/share/icons/hicolor/512x512/apps/$app_id.png"
  ln -s "usr/share/icons/hicolor/512x512/apps/$app_id.png" "$appdir/.DirIcon"
  cd "$work"
  linuxdeploy --appimage-extract-and-run --appdir nh-rs --desktop-file "$app_id.desktop" --output appimage
  install -m755 ./*.AppImage "$DIST/$name-${VERSION}-x86_64.AppImage"
)

build_flatpak() (
  set -euo pipefail
  # Flatpak keys its cache by manifest path and always rebuilds directory sources.
  local cache="$PWD/target/flatpak-$variant"
  mkdir -p "$cache"
  exec 9>"$cache/lock"
  flock 9
  work=$(mktemp -d "$cache/work.XXXXXX")
  trap 'rm -rf -- "$work"; rm -f -- "$cache/source.tar"' EXIT
  mkdir -p "$work/source/.cargo"
  cp -R Cargo.toml Cargo.lock build.rs CHANGELOG.md CHANGELOG_EN.md LICENSE README.md src assets "$work/source/"
  cp packaging/nh-rs.flatpak.json "$work/nh-rs.json"
  branch=stable
  if [[ $variant == local-web ]]; then
    branch=local-web
    sed -i -e 's/"branch": "stable"/"branch": "local-web"/' \
      -e 's/cargo build --release --frozen/cargo build --release --frozen --features local-web/' "$work/nh-rs.json"
  fi
  cd "$work/source"
  cargo vendor --locked vendor > .cargo/config.toml
  cd "$work"
  tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf "$cache/source.tar" source
  checksum=$(sha256sum "$cache/source.tar" | cut -d ' ' -f 1)
  sed "s|\"type\": \"dir\", \"path\": \"source\"|\"type\": \"archive\", \"path\": \"source.tar\", \"sha256\": \"$checksum\"|" \
    nh-rs.json > "$cache/nh-rs.json"
  flatpak-builder --user --state-dir="$cache/state" --rebuild-on-sdk-change \
    --override-source-date-epoch=0 --repo=repo build "$cache/nh-rs.json"
  flatpak build-bundle repo "$DIST/$name-${VERSION}-x86_64.flatpak" \
    io.github.skadi_project.nh_rs "$branch"
)

build_variant() {
  local variant=$1 name=nh-rs format
  local binary="$PWD/target/release/nh-rs"
  local features=(--no-default-features)
  if [[ $variant == local-web ]]; then
    name=nh-rs-local-web
    features+=(--features local-web)
  fi
  for format in "${formats[@]}"; do
    case "$format" in
      bin|zip|appimage)
        cargo build --release --locked --target-dir target "${features[@]}"
        install -m755 "$binary" "$DIST/$name-${VERSION}-linux-x86_64.bin"
        break ;;
    esac
  done
  for format in "${formats[@]}"; do
    case "$format" in
      zip) bash packaging/make-zip.sh "$binary" "$name" ;;
      deb)
        if [[ -f /etc/debian_version ]]; then
          bash packaging/build-deb.sh native "$variant"
        else
          bash packaging/build-deb.sh docker "$variant"
        fi ;;
      deb-docker) bash packaging/build-deb.sh docker "$variant" ;;
      deb-native) bash packaging/build-deb.sh native "$variant" ;;
      appimage) appimage ;;
      flatpak) build_flatpak ;;
    esac
  done
}

if [[ $minimum == true ]]; then build_variant minimum; fi
if [[ $local_web == true ]]; then build_variant local-web; fi
echo "Готово: $DIST/"
