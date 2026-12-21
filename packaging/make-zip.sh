#!/usr/bin/env bash
# Portable-zip с релизным бинарником (§10 `AGENTS.md`, этап 10).
#
# Запуск из корня репозитория после `cargo build --release`:
#   packaging/make-zip.sh
# Артефакт: nh-rs-<версия>-linux-x86_64.zip в каталоге dist/.
# Архиватор — python3 (внешняя утилита `zip` не требуется).
set -euo pipefail

cd "$(dirname "$0")/.."

VERSION="$(grep -m1 '^version' Cargo.toml | cut -d '"' -f 2)"
NAME="nh-rs-${VERSION}-linux-x86_64"
STAGE="dist/${NAME}"

if [[ ! -f target/release/nh-rs ]]; then
  echo "error: нет target/release/nh-rs — сначала выполните cargo build --release" >&2
  exit 1
fi

rm -rf "${STAGE}"
mkdir -p "${STAGE}"
cp target/release/nh-rs LICENSE README.md "${STAGE}/"

mkdir -p dist
rm -f "dist/${NAME}.zip"
python3 - "$STAGE" "dist/${NAME}.zip" << 'PY'
import os, sys, zipfile
stage, out = sys.argv[1], sys.argv[2]
base = os.path.dirname(stage)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
    for root, _, files in os.walk(stage):
        for name in sorted(files):
            path = os.path.join(root, name)
            zf.write(path, os.path.relpath(path, base))
PY

echo "Готово: dist/${NAME}.zip"