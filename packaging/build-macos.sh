#!/usr/bin/env bash
# Сборка universal .app и .dmg в dist/ (macOS; этап M4 docs/plan.md).
#
# Запуск на macOS (CI-раннер или локально):
#   bash packaging/build-macos.sh
# Артефакт: dist/nh-rs-<версия>-macos-universal.dmg
#   (внутри .app c универсальным бинарником arm64+x86_64).
#
# Шаги: release-сборка обоих darwin-таргетов → lipo -create (+ проверка
# lipo -archs) → структура .app (Info.plist из шаблона packaging/macos/,
# .icns из assets/logo.png через sips+iconutil) → ad-hoc подпись
# (codesign --sign -; без нотаризации) → .dmg через hdiutil c симлинком
# на «Applications».
#
# Variant: только ядро (без фичи local-web) — macOS-бета вне его приёмки.
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ $(uname -s) != 'Darwin' ]]; then
  echo 'Скрипт рассчитан на macOS (нужны lipo, sips, iconutil, codesign, hdiutil).' >&2
  exit 1
fi

VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
DIST="$PWD/dist"
WORK="$PWD/target/macos-package"
DMG="$DIST/nh-rs-${VERSION}-macos-universal.dmg"

mkdir -p "$DIST" "$WORK"

# 1. Release-сборка обоих таргетов (ядро; --no-default-features — как
#    минимальный вариант в build-linux.sh).
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  rustup target add "$target"
  cargo build --release --locked --no-default-features --target "$target"
done

# 2. Universal-бинарник: слияние и контроль архитектур.
BIN="$WORK/nh-rs"
lipo -create \
  -output "$BIN" \
  target/aarch64-apple-darwin/release/nh-rs \
  target/x86_64-apple-darwin/release/nh-rs
archs=$(lipo -archs "$BIN")
if [[ " $archs " != *" arm64 "* || " $archs " != *" x86_64 "* ]]; then
  echo "lipo -archs: ожидалось «arm64 x86_64», получено «$archs»" >&2
  exit 1
fi

# 3. Структура .app: бинарник, Info.plist из шаблона (подстановка версии).
APP="$WORK/nh-rs.app"
rm -rf -- "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m755 "$BIN" "$APP/Contents/MacOS/nh-rs"
sed "s/__VERSION__/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"
# PkgInfo — сигнатура типа бандла (требуется рядом с Info.plist).
printf 'APPL????' > "$APP/Contents/PkgInfo"

# 4. Иконка: assets/logo.png → .iconset → .icns (sips + iconutil).
#    512@2x (1024px) — апскейл из 512-го исходника (для беты достаточно).
iconset="$WORK/nh-rs.iconset"
rm -rf -- "$iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" assets/logo.png --out "$iconset/icon_${size}x${size}.png" > /dev/null
  sips -z "$((size * 2))" "$((size * 2))" assets/logo.png --out "$iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$iconset" -o "$APP/Contents/Resources/nh-rs.icns"

# 5. Ad-hoc подпись всего бандла (нужна для запуска на Apple Silicon;
#    --timestamp=none, потому что таймстемп-сервер требует сертификат).
codesign --force --sign - --timestamp=none "$APP"

# 6. .dmg: .app + симлинк на «Applications» (классический расклад).
root="$WORK/dmg"
rm -rf -- "$root"
mkdir -p "$root"
cp -R "$APP" "$root/"
ln -s /Applications "$root/Applications"
rm -f -- "$DMG"
hdiutil create -volname 'nh-rs' -srcfolder "$root" -ov -format UDZO "$DMG"

echo "Готово: $DMG"
