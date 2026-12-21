#!/usr/bin/env bash
# Используется как внутри Debian-контейнера, так и на нативном Debian.
set -euo pipefail
out=${1:-/build/out}
command -v dpkg-shlibdeps >/dev/null || { echo 'Установите dpkg-dev.' >&2; exit 1; }
cargo build --release --locked
mkdir -p "$out"
cargo deb --no-build --output "$out/"
packages=("$out"/nh-rs_*_amd64.deb)
[[ ${#packages[@]} == 1 && -s ${packages[0]} ]]
deb=${packages[0]}
dpkg-deb -f "$deb" Package Version Architecture Depends
[[ $(dpkg-deb -f "$deb" Package) == nh-rs && $(dpkg-deb -f "$deb" Architecture) == amd64 ]]
if [[ $(dpkg-deb -f "$deb" Depends) != *libc6* ]]; then
  echo 'Пакет отклонён: dpkg-shlibdeps не определил системные зависимости.' >&2
  exit 1
fi
dpkg-deb --contents "$deb"
