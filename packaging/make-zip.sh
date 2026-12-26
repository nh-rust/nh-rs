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

if [[ ! -f target/release/nh-rs ]]; then
  echo "error: нет target/release/nh-rs — сначала выполните cargo build --release" >&2
  exit 1
fi

mkdir -p dist
python3 - "$NAME" << 'PY'
from pathlib import Path
from tempfile import TemporaryDirectory
import sys, zipfile

name = sys.argv[1]
with TemporaryDirectory(dir='dist') as tmp:
    archive = Path(tmp) / (name + '.zip')
    with zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED) as zf:
        zf.writestr(f'{name}/nh-rs-portable.txt', 'nh-rs portable v1\n')
        for path in map(Path, ['target/release/nh-rs', 'LICENSE', 'README.md']):
            zf.write(path, f'{name}/{path.name}')
    archive.replace(Path('dist') / archive.name)
PY

echo "Готово: dist/${NAME}.zip"
