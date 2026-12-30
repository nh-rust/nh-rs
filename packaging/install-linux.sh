#!/usr/bin/env bash
set -euo pipefail

REPO="${NH_RS_REPO:-nh-rust/nh-rs}"
case ${1-} in
  '')
    printf '%s\n' 'Вариант установки nh-rs:' \
      '  1) Без local-web' \
      '  2) С local-web (по умолчанию)'
    while true; do
      IFS= read -r -p 'Выберите вариант [2]: ' choice || exit 0
      case "$choice" in
        1) VARIANT=minimum; break ;;
        2|'') VARIANT=local-web; break ;;
        *) echo 'Выберите 1 или 2.' ;;
      esac
    done
    ;;
  minimum|--minimum) VARIANT=minimum ;;
  local-web|--local-web) VARIANT=local-web ;;
  *) echo 'Использование: bash packaging/install-linux.sh [--minimum|--local-web]' >&2; exit 2 ;;
esac
API="https://api.github.com/repos/${REPO}/releases/latest"
APP_ID="io.github.skadi_project.nh_rs"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

command -v curl >/dev/null || { echo "Требуется curl" >&2; exit 1; }
command -v python3 >/dev/null || { echo "Требуется python3" >&2; exit 1; }

install_runtime_dependencies() {
  local distro=${ID:-}
  if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    distro=${ID:-$distro}
  fi
  case "$distro" in
    debian|ubuntu)
      sudo apt update
      sudo apt install -y \
        libxcb1 libxkbcommon0 libxkbcommon-x11-0 libdbus-1-3 libglib2.0-0 \
        libvulkan1 libfontconfig1 libwayland-client0 "$@"
      ;;
    arch|manjaro|endeavouros)
      sudo pacman -S --needed --noconfirm \
        libxcb libxkbcommon libxkbcommon-x11 dbus glib2 vulkan-icd-loader \
        fontconfig wayland "$@"
      ;;
    *)
      echo "Не удалось автоматически установить runtime-библиотеки для '$distro'. Установите их через менеджер пакетов вашей системы." >&2
      return 1
      ;;
  esac
}

install_shortcut() {
  local executable=$1 format=$2 assets data_home shortcut
  assets=$(dirname -- "${BASH_SOURCE[0]}")/../assets
  data_home=${XDG_DATA_HOME:-}
  [[ "$data_home" == /* ]] || data_home="$HOME/.local/share"
  # Use separate desktop IDs so the two portable formats can coexist.
  shortcut="$data_home/applications/$APP_ID-$format.desktop"

  if [[ -f "$assets/logo.png" ]]; then
    install -Dm644 -- "$assets/logo.png" "$data_home/icons/hicolor/512x512/apps/$APP_ID.png"
  fi
  python3 - "$executable" "$assets/$APP_ID.desktop" > "$TMP_DIR/nh-rs.desktop" <<'PY'
import sys
from pathlib import Path

executable, template = sys.argv[1:]
# Escape the Exec argument, then escape it again for the desktop file's string format.
argument = ''.join('\\' + char if char in '\\"`$' else char for char in executable)
argument = argument.replace('\\', '\\\\').replace('%', '%%')
argument = argument.replace('\n', r'\n').replace('\r', r'\r').replace('\t', r'\t')
# GLib looks up the first token before expanding %% field codes.
launcher = '/usr/bin/env ' if '%' in executable else ''
exec_line = f'Exec={launcher}"{argument}"'
path = Path(template)
default_template = '[Desktop Entry]\nType=Application\nName=nh-rs\nExec=nh-rs\nTerminal=false\nCategories=Graphics;Viewer;'
entry = path.read_text(encoding='utf-8') if path.is_file() else default_template
for line in entry.splitlines():
    print(exec_line if line == 'Exec=nh-rs' else line)
PY
  install -Dm644 -- "$TMP_DIR/nh-rs.desktop" "$shortcut"
  echo "Ярлык в меню приложений: $shortcut"
}

echo "Формат установки последнего релиза nh-rs:"
FORMAT=''
select FORMAT in deb appimage zip flatpak; do
  case "$FORMAT" in deb|appimage|zip|flatpak) break ;; *) echo "Выберите 1–4" ;; esac
done
[[ -n $FORMAT ]] || exit 0

curl -fsSL "$API" -o "$TMP_DIR/release.json"
ASSET="$(python3 - "$TMP_DIR/release.json" "$FORMAT" "$VARIANT" <<'PY'
import json, sys
release = json.load(open(sys.argv[1], encoding="utf-8"))
kind, variant = sys.argv[2:]
prefix = 'nh-rs-local-web' if variant == 'local-web' else 'nh-rs'
version = release['tag_name'].removeprefix('v')
suffix = {"deb": "_amd64.deb", "appimage": "-x86_64.AppImage", "zip": "-linux-x86_64.zip", "flatpak": "-x86_64.flatpak"}[kind]
start = f'{prefix}_{version}-' if kind == 'deb' else f'{prefix}-{version}'
assets = [a for a in release.get('assets', []) if (
    a['name'].startswith(start) and a['name'].endswith(suffix) if kind == 'deb'
    else a['name'] == start + suffix
)]
if not assets:
    raise SystemExit(f"В последнем релизе нет варианта {variant} формата {kind}")
print(assets[0]["browser_download_url"])
PY
)"
FILE="$TMP_DIR/${ASSET##*/}"
curl -fL --retry 3 "$ASSET" -o "$FILE"

case "$FORMAT" in
  deb)
    command -v dpkg >/dev/null || { echo "Для установки DEB требуется dpkg" >&2; exit 1; }
    [[ -f /etc/debian_version ]] || { echo "Формат DEB поддерживается только на Debian/Ubuntu" >&2; exit 1; }
    install_runtime_dependencies "$FILE"
    ;;
  appimage)
    DEST="${HOME}/.local/bin/nh-rs.AppImage"
    install -D -m 0755 "$FILE" "$DEST"
    echo "Установлено: $DEST"
    install_shortcut "$DEST" appimage
    ;;
  zip)
    install_runtime_dependencies
    DEST="${HOME}/.local/opt/nh-rs"
    mkdir -p "$DEST"
    python3 - "$FILE" "$DEST" "$VARIANT" <<'PY'
import re, shutil, sys, zipfile
from pathlib import Path
from tempfile import TemporaryDirectory

root = Path(sys.argv[2])
package = Path(sys.argv[1]).stem
prefix = 'nh-rs-local-web' if sys.argv[3] == 'local-web' else 'nh-rs'
if not re.fullmatch(rf'{prefix}-[0-9][0-9A-Za-z.+-]*-linux-x86_64', package):
    raise SystemExit('Некорректное имя portable-архива')
with zipfile.ZipFile(sys.argv[1]) as z, TemporaryDirectory(dir=root) as stage:
    staged = []
    for name in ('nh-rs', 'LICENSE', 'README.md', 'README_EN.md', 'nh-rs-portable.txt'):
        member = f'{package}/{name}'
        if name in ('README_EN.md', 'nh-rs-portable.txt') and member not in z.namelist():
            continue  # Older ZIPs may lack the translation and portable marker.
        temporary = Path(stage) / name
        with z.open(member) as source, temporary.open('xb') as destination:
            shutil.copyfileobj(source, destination)
        temporary.chmod(0o755 if name == 'nh-rs' else 0o644)
        staged.append(temporary)
    for temporary in staged:
        temporary.replace(root / temporary.name)
PY
    echo "Распаковано в: $DEST"
    install_shortcut "$DEST/nh-rs" zip
    ;;
  flatpak)
    command -v flatpak >/dev/null || { echo "Для установки Flatpak требуется flatpak" >&2; exit 1; }
    flatpak install --user --noninteractive "$FILE"
    branch=stable
    if [[ $VARIANT == local-web ]]; then branch=local-web; fi
    flatpak make-current --user "$APP_ID" "$branch"
    ;;
esac
