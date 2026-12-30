#!/usr/bin/env bash
# Компиляция и упаковка DEB без доступа контейнера к рабочему дереву Arch.
set -euo pipefail
cd "$(dirname "$0")/.."
variant=${2:-minimum}
case $variant in
  minimum) name=nh-rs ;;
  local-web) name=nh-rs-local-web ;;
  *) echo 'Вариант DEB: minimum или local-web.' >&2; exit 2 ;;
esac
mkdir -p target dist
work=$(mktemp -d "$PWD/target/deb.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
case ${1:-docker} in
  docker)
    if ! command -v docker >/dev/null || ! docker info >/dev/null; then
      echo 'Нужен запущенный Docker с доступом для текущего пользователя. См. BUILD.md → DEB.' >&2
      exit 1
    fi
    image=nh-rs-deb:trixie-amd64
    docker build --platform linux/amd64 -t "$image" packaging/debian
    cache="$PWD/target/deb-docker"
    mkdir -p "$cache/cargo" "$cache/target" "$work/target"
    # Cargo checks source modification times against the persistent /build/target.
    cp -pR Cargo.toml Cargo.lock build.rs CHANGELOG.md CHANGELOG_EN.md LICENSE README.md src assets "$work/"
    docker run --rm --platform linux/amd64 --user "$(id -u):$(id -g)" \
      --mount "type=bind,src=$work,dst=/build" \
      --mount "type=bind,src=$cache/target,dst=/build/target" \
      --mount "type=bind,src=$cache/cargo,dst=/cache" \
      "$image" /build/out "$variant"
    ;;
  native) CARGO_TARGET_DIR="$PWD/target" bash packaging/debian/build.sh "$work/out" "$variant" ;;
  *) echo 'Использование: bash packaging/build-deb.sh [docker|native] [minimum|local-web]' >&2; exit 2 ;;
esac
mv -v "$work/out"/"$name"_*_amd64.deb dist/
