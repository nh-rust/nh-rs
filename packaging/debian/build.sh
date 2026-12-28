#!/usr/bin/env bash
# Используется как внутри Debian-контейнера, так и на нативном Debian.
set -euo pipefail
out=${1:-/build/out}
name=nh-rs
args=(--no-default-features)
case ${2:-minimum} in
  minimum) ;;
  local-web) name=nh-rs-local-web; args+=(--variant local-web) ;;
  *) exit 2 ;;
esac
command -v dpkg-shlibdeps >/dev/null || { echo 'Установите dpkg-dev.' >&2; exit 1; }
mkdir -p "$out"
cargo deb --locked "${args[@]}" --output "$out/"
packages=("$out"/"$name"_*_amd64.deb)
[[ ${#packages[@]} == 1 && -s ${packages[0]} ]]
deb=${packages[0]}
dpkg-deb -f "$deb" Package Version Architecture Depends
[[ $(dpkg-deb -f "$deb" Package) == "$name" && $(dpkg-deb -f "$deb" Architecture) == amd64 ]]
if [[ $(dpkg-deb -f "$deb" Depends) != *libc6* ]]; then
  echo 'Пакет отклонён: dpkg-shlibdeps не определил системные зависимости.' >&2
  exit 1
fi
dpkg-deb --contents "$deb"
