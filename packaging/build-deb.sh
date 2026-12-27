#!/usr/bin/env bash
# Компиляция и упаковка DEB без доступа контейнера к рабочему дереву Arch.
set -euo pipefail
cd "$(dirname "$0")/.."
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
    cp -R Cargo.toml Cargo.lock build.rs CHANGELOG.md CHANGELOG_EN.md LICENSE README.md src assets "$work/"
    docker run --rm --platform linux/amd64 --user "$(id -u):$(id -g)" \
      --mount "type=bind,src=$work,dst=/build" \
      --mount "type=bind,src=$cache/target,dst=/build/target" \
      --mount "type=bind,src=$cache/cargo,dst=/cache" \
      "$image"
    ;;
  native) bash packaging/debian/build.sh "$work/out" ;;
  *) echo 'Использование: bash packaging/build-deb.sh [docker|native]' >&2; exit 2 ;;
esac
mv -v "$work/out"/nh-rs_*_amd64.deb dist/
