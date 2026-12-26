#!/usr/bin/env bash
set -euo pipefail

REPO="${NH_RS_REPO:-nh-rust/nh-rs}"
API="https://api.github.com/repos/${REPO}/releases/latest"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

command -v curl >/dev/null || { echo "Требуется curl" >&2; exit 1; }
command -v python3 >/dev/null || { echo "Требуется python3" >&2; exit 1; }

echo "Формат установки последнего релиза nh-rs:"
select FORMAT in deb appimage zip flatpak; do
  case "$FORMAT" in deb|appimage|zip|flatpak) break ;; *) echo "Выберите 1–4" ;; esac
done

curl -fsSL "$API" -o "$TMP_DIR/release.json"
ASSET="$(python3 - "$TMP_DIR/release.json" "$FORMAT" <<'PY'
import json, sys
release = json.load(open(sys.argv[1], encoding="utf-8"))
kind = sys.argv[2]
suffix = {"deb": "_amd64.deb", "appimage": "-x86_64.AppImage", "zip": "-linux-x86_64.zip", "flatpak": "-x86_64.flatpak"}[kind]
assets = [a for a in release.get("assets", []) if a["name"].endswith(suffix)]
if not assets:
    raise SystemExit(f"В последнем релизе нет артефакта формата {kind}")
print(assets[0]["browser_download_url"])
PY
)"
FILE="$TMP_DIR/${ASSET##*/}"
curl -fL --retry 3 "$ASSET" -o "$FILE"

case "$FORMAT" in
  deb)
    command -v dpkg >/dev/null || { echo "Для установки DEB требуется dpkg" >&2; exit 1; }
    sudo apt install "$FILE"
    ;;
  appimage)
    DEST="${HOME}/.local/bin/nh-rs.AppImage"
    install -D -m 0755 "$FILE" "$DEST"
    echo "Установлено: $DEST"
    ;;
  zip)
    DEST="${HOME}/.local/opt/nh-rs"
    mkdir -p "$DEST"
    python3 - "$FILE" "$DEST" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    root = sys.argv[2]
    for item in z.infolist():
        if item.filename.startswith("/") or ".." in item.filename.split("/"):
            raise SystemExit("Архив содержит небезопасный путь")
    z.extractall(root)
PY
    chmod +x "$DEST/nh-rs" 2>/dev/null || true
    echo "Распаковано в: $DEST"
    ;;
  flatpak)
    command -v flatpak >/dev/null || { echo "Для установки Flatpak требуется flatpak" >&2; exit 1; }
    flatpak install --user --noninteractive "$FILE"
    ;;
esac
