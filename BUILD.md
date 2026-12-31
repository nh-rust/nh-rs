# Ручная сборка nh-rs

[English version](BUILD_EN.md)

Инструкция для **nh-rs**, архитектура **x86-64** (macOS — универсальная: arm64 + x86_64). В примерах имён файлов указана версия исходников 1.9.0. Скрипты берут версию из `Cargo.toml`. Собирайте Linux-версию на Linux, Windows-версию — на Windows 10/11 x64, macOS-версию — на macOS или в CI. Для обычной сборки достаточно раздела [Linux](#linux) или [Windows](#windows). Для личного использования доступна [сборка под конкретное железо](#сборка-под-конкретное-железо).

| ОС      | Формат                       | Что нужно сверх базовой сборки                   | Результат                           |
| ------- | ---------------------------- | ------------------------------------------------ | ----------------------------------- |
| Linux   | [Бинарник](#linux)           | —                                                | `dist/nh-rs-1.9.0-linux-x86_64.bin` |
| Linux   | [Portable ZIP](#linux-zip)   | Bash, Python 3                                   | `dist/nh-rs-1.9.0-linux-x86_64.zip` |
| Linux   | [DEB](#deb)                  | Docker на Arch или нативный Debian/Ubuntu        | `dist/nh-rs_1.9.0-1_amd64.deb`      |
| Linux   | [AppImage](#appimage)        | curl, desktop-file-utils, file, binutils         | `dist/nh-rs-1.9.0-x86_64.AppImage`  |
| Linux   | [Flatpak](#flatpak)          | Flatpak, flatpak-builder, Freedesktop SDK и Rust | `dist/nh-rs-1.9.0-x86_64.flatpak`   |
| Windows | [EXE](#windows)              | —                                                | `dist\nh-rs-1.9.0-windows-x64.exe`  |
| Windows | [Portable ZIP](#windows-zip) | PowerShell, `Compress-Archive`                   | `dist\nh-rs-1.9.0-windows-x64.zip`  |
| Windows | [Установщик EXE](#nsis)      | NSIS 3                                           | `dist\nh-rs-1.9.0-setup-x64.exe`    |
| Windows | [MSI](#msi)                  | .NET SDK, WiX Toolset                            | `dist\nh-rs-1.9.0-x64.msi`          |
| macOS   | [Universal `.dmg`](#macos)   | macOS (Xcode CLT) или CI (workflow «macOS»)      | `dist/nh-rs-1.9.0-macos-universal.dmg` |

В таблице — обычные артефакты. В сборке с веб-сервером префикс `nh-rs` заменяется на `nh-rs-local-web`, например `nh-rs-local-web-1.9.0-x86_64.AppImage` или `nh-rs-local-web_1.9.0-1_amd64.deb`. Имя исполняемого файла внутри пакетов остаётся `nh-rs` / `nh-rs.exe`. [English build guide](BUILD_EN.md).

## Куда попадают сборки

Все готовые файлы сохраняются в **`dist/` в корне проекта**. После установки зависимостей из нужных разделов можно собрать несколько форматов одной командой:

```bash
# Linux: бинарник и выбранные пакеты
bash packaging/build-linux.sh bin zip deb appimage flatpak
```

```powershell
# Windows: EXE и выбранные пакеты; MSVC-окружение загружается автоматически
.\packaging\windows\build.bat -Zip -Nsis -Msi
```

Без флагов варианта каждый выбранный формат собирается в двух вариантах. Без указания форматов скрипты собирают только бинарники. Чтобы собрать один вариант, добавьте `--minimum` или `--local-web` на Linux либо `-Minimum` или `-LocalWeb` на Windows. Например:

```bash
bash packaging/build-linux.sh --local-web zip appimage
```

```powershell
.\packaging\windows\build.bat -Minimum -Zip
```

Результаты находятся в `dist/`; обычный `cargo build` по-прежнему собирает вариант без `local-web`. Flatpak использует ветку `stable` для обычной сборки и `local-web` для веб-сборки. Пакеты DEB двух вариантов заменяют друг друга.

### Повторная сборка

На каждой ОС обе редакции используют общий каталог Cargo `target/`. При смене редакции Cargo повторно использует совместимые зависимости и собирает компоненты, которым нужны другие функции. В `target/release/` находится последний собранный вариант. Готовые файлы обеих редакций сохраняются под разными именами в `dist/`.

Например, после `bash packaging/build-linux.sh --minimum bin` запустите `bash packaging/build-linux.sh --minimum zip`. Если исходники и параметры совпадают, Cargo берёт готовый бинарник из кэша. Упаковка ZIP выполняется заново. На Windows тот же принцип действует для EXE, ZIP, NSIS и MSI. Нативный DEB использует тот же каталог Cargo, что и остальные местные сборки Linux.

Для каждой целевой ОС требуется свой бинарник. Debian в Docker сохраняет кэш в `target/deb-docker/`. Flatpak использует отдельный кэш SDK в `target/flatpak-minimum/` и `target/flatpak-local-web/`. При совпадении исходников, зависимостей, манифеста и SDK сборщик пропускает компиляцию модуля. При изменении исходников Flatpak собирает модуль заново. Для этой упаковки нужны также `flock` (util-linux), GNU tar и `sha256sum` (coreutils).

## Исходники и общие условия

1. Установите Git или распакуйте архив исходников. Если у вас уже есть проект, откройте терминал в каталоге с `Cargo.toml` и пропустите клонирование.
2. Для первого получения зависимостей нужен интернет. API-ключ для сборки и тестов не нужен. Не включайте `.env` и личные настройки в пакеты.
3. Для сборки вне Docker используйте актуальный **Rust stable** через [rustup](https://rustup.rs/). Проект использует edition 2024; на Linux проверены Rust и Cargo 1.100.0. Крейты, включая GPUI, устанавливает Cargo по [Cargo.lock](Cargo.lock).

Оставьте [build.rs](build.rs) рядом с `Cargo.toml`: Cargo автоматически запускает его перед компиляцией пакета. Только при сборке для Windows скрипт встраивает иконку в EXE. За создание установщиков и архивов отвечают скрипты `packaging/`.

```sh
git clone https://github.com/nh-rust/nh-rs.git
cd nh-rs
```

Все следующие команды выполняйте **из корня проекта**. Примеры рассчитаны на стандартный каталог `target/`, без `CARGO_TARGET_DIR` и `--target`. Используйте `--locked`, чтобы Cargo не менял версии зависимостей. При смене версии проекта сверяйте `Cargo.toml`, `Cargo.lock`, оба [журнала изменений](CHANGELOG.md), бейджи README и [метаданные AppStream](assets/io.github.skadi_project.nh_rs.metainfo.xml). Скрипт Windows передаёт `APP_VERSION` в NSIS из метаданных Cargo.

## Linux

Команды рассчитаны на Bash. **Если на Arch нужен только [DEB](#deb), сразу переходите к инструкции Docker**: Rust и библиотеки GPUI установятся в образе. Для нативной сборки установите системные пакеты **для одного дистрибутива**. Для [Flatpak](#flatpak) можно пропустить нативную сборку: компиляция проходит внутри SDK, снаружи нужны Git, Bash, Cargo и Flatpak.

**Debian / Ubuntu**

```bash
sudo apt update
sudo apt install git curl ca-certificates build-essential pkg-config \
  libfontconfig-dev libfreetype-dev libwayland-dev libxcb1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libdbus-1-dev libvulkan1 \
  libglib2.0-dev gsettings-desktop-schemas dconf-gsettings-backend
```

**Fedora**

```bash
sudo dnf install git curl ca-certificates gcc gcc-c++ make pkgconf-pkg-config \
  fontconfig-devel freetype-devel wayland-devel libxcb-devel \
  libxkbcommon-devel libxkbcommon-x11-devel dbus-devel vulkan-loader \
  glib2-devel gsettings-desktop-schemas dconf
```

**Arch Linux**

```bash
sudo pacman -Syu --needed git curl ca-certificates base-devel pkgconf \
  fontconfig freetype2 wayland libxcb libxkbcommon libxkbcommon-x11 dbus vulkan-icd-loader \
  glib2-devel gsettings-system-schemas dconf
```

Если Rust ещё не установлен, выполните установку от обычного пользователя:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

Соберите релиз и задайте версию для команд упаковки. Выполняйте их в том же терминале. После изменения исходников повторите сборку перед упаковкой.

```bash
rustup update stable
rustup override set stable
rustc --version
cargo --version
pkg-config --modversion dbus-1 fontconfig gio-2.0 xkbcommon xkbcommon-x11 wayland-client xcb
bash packaging/build-linux.sh bin
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
ldd "dist/nh-rs-${VERSION}-linux-x86_64.bin"
```

**Запуск:** `./dist/nh-rs-1.9.0-linux-x86_64.bin`. В выводе `ldd` не должно быть `not found`.
Для окна нужны X11 или Wayland и рабочий графический драйвер с Vulkan. Установите драйвер для своей видеокарты: одного загрузчика Vulkan недостаточно. Для системного хранения ключа нужны сеансовая шина D-Bus и Secret Service (например, GNOME Keyring или KWallet). Для выбора папки экспорта нужен `xdg-desktop-portal` с подходящим для окружения бэкендом. HTTP использует rustls, заголовки OpenSSL приложению не нужны.

### Ярлык .desktop для запуска из меню приложений

При запуске `bash packaging/install-linux.sh` сначала выберите вариант (`local-web` по Enter), затем формат. Оба варианта используют прежние имена: `nh-rs` для DEB, Flatpak и ZIP, `nh-rs.AppImage` для установленного AppImage. AppImage и ZIP получают ярлыки автоматически; DEB и Flatpak поставляют их в пакетах. Если установлены обе пользовательские ветви Flatpak, `bash packaging/uninstall-linux.sh` предлагает выбрать, какую удалить. Команды ниже нужны, если вы хотите вручную добавить в меню сборку из `dist/`.

Установите пакет `desktop-file-utils` через `apt`, `dnf` или `pacman`. Затем выполните из корня проекта:

```bash
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
SOURCE="dist/nh-rs-${VERSION}-linux-x86_64.bin"
BIN="$HOME/.local/bin/nh-rs"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON="$DATA/icons/hicolor/512x512/apps/io.github.skadi_project.nh_rs.png"
APPS="$DATA/applications"

install -Dm755 "$SOURCE" "$BIN"
install -Dm644 assets/logo.png "$ICON"
desktop-file-install --dir="$APPS" \
  --set-key=Exec --set-value="\"$BIN\"" \
  assets/io.github.skadi_project.nh_rs.desktop
desktop-file-validate "$APPS/io.github.skadi_project.nh_rs.desktop"
update-desktop-database "$APPS"
```

Команды создают `~/.local/share/applications/io.github.skadi_project.nh_rs.desktop` (или файл в `$XDG_DATA_HOME/applications`) из [шаблона проекта](assets/io.github.skadi_project.nh_rs.desktop). Если проверка прошла без ошибок, найдите **nh-rs** в меню приложений. Ярлык запускает локальную копию без терминала и работает после перемещения папки проекта.

Чтобы вручную зарегистрировать **AppImage**, перед копированием задайте `SOURCE="dist/nh-rs-${VERSION}-x86_64.AppImage"` и `BIN="$HOME/.local/bin/nh-rs.AppImage"`. Тогда скрипт удаления распознает эту установку и её ярлык. Для обновления закройте приложение и повторите команды с новой версией.

### Linux ZIP

Установите `python3` через `apt` или `dnf`, на Arch — пакет `python`. Скрипт [make-zip.sh](packaging/make-zip.sh) использует стандартный модуль `zipfile`, читает версию из Cargo.toml и упаковывает собранный бинарник, `LICENSE`, `README.md`, `README_EN.md` и метку portable-установки. Оба README также входят в Windows ZIP, NSIS и MSI.

```bash
bash packaging/build-linux.sh zip
python3 -m zipfile -t "dist/nh-rs-${VERSION}-linux-x86_64.zip"
```

Распакуйте архив и запустите `nh-rs`. Если распаковщик не сохранил права, выполните `chmod +x nh-rs` в каталоге распаковки. Системные библиотеки в ZIP не входят. Для распространения на нескольких дистрибутивах лучше собирать на самом старом из поддерживаемых окружений с совместимой glibc.

Оставьте `nh-rs-portable.txt` рядом с `nh-rs` (или `nh-rs.exe` в Windows ZIP): по этому файлу приложение распознаёт portable-установку для встроенного обновления. Для публикации используйте имена артефактов из таблицы выше и стандартное поле `digest` GitHub Releases. Встроенное обновление заменяет только приложение; дополнительные файлы и настройки остаются в своих каталогах.

### DEB

`bash packaging/build-linux.sh deb` автоматически выбирает способ сборки: на Arch и других системах без `/etc/debian_version` — Docker с **Debian 13 (trixie), amd64**, на Debian/Ubuntu — нативный. Для явного выбора используйте `deb-docker` или `deb-native`. Метаданные пакета — в `[package.metadata.deb]` файла [Cargo.toml](Cargo.toml).

#### Arch Linux → Debian через Docker

Установите Docker и запустите службу. `docker-buildx` нужен для современного сборщика BuildKit. Если Docker пишет `DEPRECATED: The legacy builder is deprecated`, установите `docker-buildx` из команды ниже.

```bash
sudo pacman -Syu --needed docker docker-buildx
sudo systemctl enable --now docker.service
docker info
```

`docker info` должен работать от вашего пользователя. Если нет доступа к сокету, настройте [доступ к Docker на Arch](https://wiki.archlinux.org/title/Docker) и заново войдите в сеанс. Запускайте скрипт без `sudo` из корня проекта:

```bash
bash packaging/build-linux.sh deb
```

Для сборки всех четырёх форматов одной командой установите также зависимости нативной сборки, ZIP и AppImage, затем выполните:

```bash
bash packaging/build-linux.sh bin zip appimage deb
```

Скрипт [build-deb.sh](packaging/build-deb.sh) собирает образ `nh-rs-deb:trixie-amd64` из [Dockerfile](packaging/debian/Dockerfile). Внутри контейнера Rust компилирует приложение из исходников под Debian, `cargo-deb` создаёт пакет, `dpkg-shlibdeps` определяет зависимости. Бинарник Arch для DEB не используется. В контейнер передаются копии исходников, ресурсов и файлов пакета; `.env`, `.git` и домашний каталог хоста не монтируются.

Первый запуск скачивает образ и зависимости. Повторные запуски используют кэш Docker и `target/deb-docker/` для Cargo и объектов Debian. Временный контейнер удаляется после завершения. Пакет переносится в `dist/` только после проверки архитектуры, имени и зависимостей. При сбое предыдущий файл той же версии сохраняется.

Проверить итоговый пакет на Arch можно без установки `dpkg` на хост:

```bash
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
docker run --rm --network none -v "$PWD/dist:/packages:ro" debian:trixie-slim \
  dpkg-deb -f "/packages/nh-rs_${VERSION}-1_amd64.deb" Package Version Architecture Depends
```

#### Нативная сборка на Debian/Ubuntu

После установки [системных библиотек и Rust](#linux) добавьте инструменты упаковки:

```bash
sudo apt install dpkg-dev liblzma-dev xz-utils
cargo install cargo-deb --version 3.8.0 --locked
command -v dpkg-shlibdeps
bash packaging/build-linux.sh deb-native
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
DEB="dist/nh-rs_${VERSION}-1_amd64.deb"
dpkg-deb -f "$DEB" Package Version Architecture Depends
dpkg-deb -c "$DEB"
```

Проверьте бинарник в `/usr/bin`, ярлык и иконку в `/usr/share`.
Установка на Debian: `sudo apt install "./$DEB"`.

### AppImage

Дополнительно нужны `curl`, `file`, `binutils` и `desktop-file-utils`.
На Arch установите их командой:

```bash
sudo pacman -Syu --needed curl file binutils desktop-file-utils
```

Скрипт ищет `linuxdeploy` в `target/appimage-tools/` и `PATH`. Если утилиты
нет, загружает [официальный AppImage linuxdeploy](https://github.com/linuxdeploy/linuxdeploy/releases) с плагином упаковки и сохраняет его в `target/appimage-tools/linuxdeploy`. Отдельно ставить `appimagetool` не требуется. При упаковке плагин может запрашивать runtime с GitHub даже при наличии `linuxdeploy` в кэше.

Скрипт явно передаёт `linuxdeploy` ярлык и кладёт рядом с ним в пакет [описание AppStream](assets/io.github.skadi_project.nh_rs.metainfo.xml). Для AppImage используется суффикс `.appdata.xml`. Установите пакет `appstream` для проверки через `appstreamcli`: при наличии этой утилиты `appimagetool`
проверяет в том числе доступность ссылок.

```bash
bash packaging/build-linux.sh appimage
```

Запустите файл из `dist/`. Если на машине нет FUSE 2, используйте `"./dist/nh-rs-${VERSION}-x86_64.AppImage" --appimage-extract-and-run`. Графический драйвер и сервер отображения предоставляет система.

### Flatpak

Этот рецепт создаёт локальный `.flatpak` из исходников. Нужны `flatpak` и `flatpak-builder` (одноимённые пакеты в Debian/Ubuntu, Fedora и Arch), а также Cargo на хосте. Пример использует ветку **25.08** для всех трёх компонентов Freedesktop и локальный ID `io.github.skadi_project.nh_rs`.

```bash
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Platform//25.08 \
  org.freedesktop.Sdk//25.08 org.freedesktop.Sdk.Extension.rust-stable//25.08
```

Скрипт подготавливает отдельное дерево исходников, загружает зависимости через `cargo vendor` и запускает [манифест Flatpak](packaging/nh-rs.flatpak.json) в SDK без сети. Из общего описания AppStream и ярлыка `flatpak-builder` создаёт каталог `share/app-info` с данными приложения и иконками для центра приложений. Артефакт создаётся командой `flatpak build-bundle`.

```bash
bash packaging/build-linux.sh flatpak
VERSION=$(grep -m1 '^version =' Cargo.toml | cut -d '"' -f 2)
```

Установка и проверка на машине с Freedesktop Platform 25.08:

```bash
flatpak install --user "./dist/nh-rs-${VERSION}-x86_64.flatpak"
flatpak run io.github.skadi_project.nh_rs
```

Для `local-web` установите `./dist/nh-rs-local-web-${VERSION}-x86_64.flatpak` и запустите `flatpak run io.github.skadi_project.nh_rs//local-web`. Если установлены обе ветви, явно укажите `//stable` или `//local-web`.

Если версия Rust внутри SDK слишком стара для `Cargo.lock`, обновите расширение Rust. При смене ветки используйте одну и ту же ветку для Platform, SDK, расширения и `runtime-version`. Данные Flatpak находятся отдельно от обычной установки, в `~/.var/app/io.github.skadi_project.nh_rs/`.

## Windows

Для обычной сборки используйте `packaging\windows\build.bat` из стандартного
PowerShell или `cmd.exe`: скрипт сам найдёт Visual Studio и загрузит x64
окружение MSVC. Напрямую `build.ps1` запускайте только из **Developer
PowerShell for VS 2022** с инструментами x64.
Установите:

1. [Visual Studio Build Tools 2022](https://visualstudio.microsoft.com/downloads/) или Visual Studio 2022 с нагрузкой **«Разработка классических приложений на C++»**, MSVC v143 для x64/x86 и Windows 10 или 11 SDK. Нужны `link.exe` и компиляторы ресурсов `rc.exe` и шейдеров Direct3D `fxc.exe` из SDK.
2. [Rustup](https://rustup.rs/) для Windows x64 с профилем MSVC и, если клонируете репозиторий, [Git for Windows](https://git-scm.com/download/win).
3. Откройте новый терминал в корне проекта. Для выпуска достаточно стандартного
   PowerShell 5.1, PowerShell 7 или `cmd.exe`. Версию для упаковки скрипт
   получит из Cargo.

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
rustup override set stable-x86_64-pc-windows-msvc
rustc -Vv
.\packaging\windows\build.bat
```

`build.bat` находится в [packaging/windows/build.bat](packaging/windows/build.bat).
Он использует `vswhere.exe`, вызывает `VsDevCmd.bat -arch=amd64
-host_arch=amd64`, проверяет `link.exe` и затем передаёт все аргументы в
`build.ps1`. Поэтому ошибка PowerShell `Имя "link.exe" не распознано` не
возникает из-за незагруженного окружения. Если скрипт сообщает, что
`link.exe` не найден, в Visual Studio Installer добавьте workload
«Разработка классических приложений на C++», MSVC v143 для x64/x86 и Windows
10/11 SDK.

**Запуск:** `& .\dist\nh-rs-1.9.0-windows-x64.exe`. Приложение собрано как
графическое: при запуске из Проводника открывается окно `nh-rs` без консоли. Иконка [nh-rs.ico](assets/nh-rs.ico) уже встроена в EXE. Если GPUI не нашёл `fxc.exe`, проверьте установку Windows SDK и перед повторной сборкой укажите путь:

```powershell
$Fxc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" |
    Sort-Object FullName -Descending | Select-Object -First 1
if (-not $Fxc) { throw 'Установите Windows SDK с fxc.exe' }
$env:GPUI_FXC_PATH = $Fxc.FullName
```

Для запуска на другом ПК может понадобиться [Microsoft Visual C++ Redistributable x64](https://aka.ms/vs/17/release/vc_redist.x64.exe). В терминале разработчика проверьте зависимости командой `dumpbin /dependents .\dist\nh-rs-1.9.0-windows-x64.exe`. Ключ хранится через встроенный Windows Credential Manager.

### Windows ZIP

Скрипт использует встроенный `Compress-Archive`. В корне архива находятся `nh-rs.exe`, `LICENSE`, оба README и `nh-rs-portable.txt`. Установка не требуется; настройки сохраняются в профиле Windows.

```powershell
.\packaging\windows\build.bat -Zip
```

### NSIS

Для интерактивной установки последнего опубликованного выпуска запустите `.\packaging\windows\install.bat`. Сначала выберите вариант (`local-web` по Enter), затем NSIS или MSI. При запуске скачанного `.exe` или `.msi` вариант уже задан самим пакетом. Оба варианта устанавливают `nh-rs.exe`.

Установите [NSIS 3](https://nsis.sourceforge.io/Download) с Modern UI 2. Скрипт ищет `makensis.exe` в стандартной папке NSIS или в `PATH`, передаёт версию из Cargo в [nh-rs.nsis](packaging/windows/nh-rs.nsis) и создаёт установщик непосредственно в `dist/`.

```powershell
.\packaging\windows\build.bat -Nsis
```

Для проверки откройте установщик из `dist`. Он устанавливает приложение в `%LOCALAPPDATA%\Programs\nh-rs` для текущего пользователя, создаёт ярлыки и запись удаления. Установщик и деинсталлятор используют `assets/nh-rs.ico`.

### MSI

Мастер установки для всех пользователей. По умолчанию программа устанавливается в `Program Files\nh-rs`. Для сборки нужны [.NET SDK 10 x64](https://dotnet.microsoft.com/download/dotnet/10.0) и [WiX Toolset CLI 5.0.2](https://www.nuget.org/packages/wix/5.0.2). Установка инструмента в локальный каталог нужна один раз. `--allow-roll-forward` позволяет запустить инструмент на более новой среде .NET.

```powershell
dotnet tool install wix --version 5.0.2 --tool-path .\target\wix --allow-roll-forward
.\target\wix\wix.exe --version
```

При первом запуске скрипт скачивает `WixToolset.UI.wixext/5.0.2` из NuGet в кэш WiX текущего пользователя. Он создаёт RTF для мастера из `LICENSE` и передаёт версию из Cargo в [файл WiX](packaging/windows/nh-rs.wxs). Для следующих выпусков сохраняйте тот же `UpgradeCode`. Для MSI используйте версию из трёх чисел без `v`, суффикса `-beta` и метаданных сборки.

```powershell
.\packaging\windows\build.bat -Msi
```

Закройте приложение и откройте MSI. В русскоязычном мастере примите лицензию, выберите каталог и подтвердите установку с правами администратора. Запустите **nh-rs** из меню «Пуск». Новый пакет заменяет и предыдущую сборку MSI 1.0.0. Удаление: «Параметры → Приложения → nh-rs → Удалить».

Если окно установки исчезает, запустите MSI из PowerShell с журналом:

```powershell
$Msi = (Resolve-Path '.\dist\nh-rs-1.9.0-x64.msi').Path
$Log = Join-Path $env:TEMP 'nh-rs-install.log'
$ArgsMsi = '/i "{0}" /L*v "{1}" /norestart' -f $Msi, $Log
$Install = Start-Process msiexec.exe -ArgumentList $ArgsMsi -Wait -PassThru
$Install.ExitCode
$Log
```

Код `0` означает успех, `3010` — успех с требованием перезагрузки, `1602` — отмену. При `1603` найдите в журнале первую строку `Return value 3` или `Код возврата 3` и проверьте сообщение непосредственно перед ней.

## macOS

Бета-поддержка (ядро): универсальный `.app` в `.dmg`, минимум macOS 12
Monterey. Сборка только ядра — `--no-default-features` (без `local-web`).

**Сборка.** Только нативно: на macOS с Xcode Command Line Tools или в CI.
Скрест-сборка с Linux/Windows нерентабельна — `ring` и `cc` требуют SDK macOS
(итог спика M0, см. [docs/plan.md](docs/plan.md)).

```bash
bash packaging/build-macos.sh   # результат — dist/nh-rs-1.9.0-macos-universal.dmg
```

Скрипт собирает релиз для `aarch64-apple-darwin` и `x86_64-apple-darwin`
(`--locked`), объединяет бинарники через `lipo` (контроль `lipo -archs` =
«arm64 x86_64»), собирает `.app` (иконка из `assets/logo.png` через
sips/iconutil, `Info.plist` из `packaging/macos/Info.plist`), выполняет
ad-hoc-подпись (`codesign --sign - --timestamp=none`) и создаёт `.dmg`
через `hdiutil` (UDZO, симлинк «Applications»).

**Получение артефакта из CI.** Workflow «macOS»
(`.github/workflows/macos.yml`) запускается только вручную
(`workflow_dispatch`: вкладка Actions → workflow «macOS» → «Run workflow»):
push-триггеры намеренно отключены, чтобы джоб `package` не тратил LTO-минуты
macOS на каждый пуш. Джоб `check` проверяет оба darwin-
таргета, джоб `package` собирает `.dmg` и выгружает его артефактом
`nh-rs-macos-universal` (хранение 30 дней). Скачивание: страница запуска
workflow → раздел **Artifacts** → `nh-rs-macos-universal`.

**Установка.** Откройте `.dmg` и перенесите **nh-rs** в «Applications».
Сборка не сертифицирована Apple (нотаризации нет, подпись ad-hoc): при
первом запуске Gatekeeper может закрыть окно — откройте приложение через
контекстное меню («Открыть») либо выполните в Терминале:

```bash
xattr -dr com.apple.quarantine /Applications/nh-rs.app
```

## Сборка под конкретное железо

В 1.9.0 обычный release использует `lto = "fat"` и `opt-level = 3`. Если приложение будет работать только на этом компьютере, можно дополнительно разрешить компилятору инструкции текущего процессора через `-C target-cpu=native`. Ускорение зависит от задачи. На другом CPU или в виртуальной машине с другим набором инструкций программа может аварийно завершиться. Не распространяйте такую сборку.

Установите зависимости по разделу своей ОС. Выполняйте команды из корня проекта в терминале без собственных `RUSTFLAGS` и `CARGO_ENCODED_RUSTFLAGS`. Флаг действует только на эту сборку. Отдельный каталог `target/native` оставляет обычные артефакты и `dist/` без изменений.

**Linux (Bash):**

```bash
RUSTFLAGS='-C target-cpu=native' cargo build --release --locked --target-dir target/native
```

**Windows (Developer PowerShell x64, MSVC и Windows SDK):**

```powershell
$previous = $env:RUSTFLAGS
try {
    $env:RUSTFLAGS = '-C target-cpu=native'
    cargo build --release --locked --target-dir target/native
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
} finally {
    $env:RUSTFLAGS = $previous
}
```

Результат: `target/native/release/nh-rs` на Linux или `target\native\release\nh-rs.exe` на Windows. Для варианта с веб-сервером добавьте `--features local-web` в конец команды `cargo build`. Имя файла одинаковое: при необходимости сохраните первую сборку отдельно. Для переносимой версии снова используйте обычный скрипт своей ОС.

## Проверка результата

- Для проверки кода на обеих ОС выполните `cargo test --locked` и `cargo test --locked --features local-web`. Полный список проверок и описание тестов — в [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
- Используйте отдельную тестовую учётную запись и [изолируйте окружение](docs/DEVELOPMENT.md#тесты). Задайте `secret_backend = "session"`, направьте `NH_RS_IMAGE_HOSTS` и `NH_RS_PREVIEW_HOSTS` на локальный сервер синтетических изображений. Мок API сам по себе не изолирует хранилище и запросы изображений. Передайте те же переменные в Flatpak через `--env`.
- Запустите **файл из пакета** на целевой системе. Для тестовых данных перед запуском задайте `export NH_RS_MOCK_API=1` в Bash или `$env:NH_RS_MOCK_API = '1'` в PowerShell. Для Flatpak используйте `flatpak run --env=NH_RS_MOCK_API=1 --env=NH_RS_IMAGE_HOSTS="${NH_RS_IMAGE_HOSTS:?}" --env=NH_RS_PREVIEW_HOSTS="${NH_RS_PREVIEW_HOSTS:?}" io.github.skadi_project.nh_rs`.
- Сверьте версию внизу настроек в разделе «О приложении». Для установщиков проверьте также повторный запуск после установки и удаление приложения.
- В обоих вариантах проверьте кнопки при сужении окна и меню трея. В `local-web` проверьте одноразовое подключение, сохранение адреса между запусками и открытие QR из скрытого окна.
- Проверьте onboarding: логотип, переключение языка до ввода ключа и предложение языка системы при отличающемся сохранённом выборе. На дисплее выше 60 Гц проверьте прокрутку; запишите ОС, оконный стек и показания FPS.

## Публикация на GitHub

Дата выпуска 1.9.0 в [журнале изменений](CHANGELOG.md#190---2026-12-31) и [AppStream](assets/io.github.skadi_project.nh_rs.metainfo.xml) — 31 декабря 2026 года. 1.9.0 — бета: помимо артефактов Linux и Windows, добавляет универсальный `.dmg` для macOS, который собирается в CI. Соберите оба варианта из одной ревизии с обновлёнными журналами изменений, которые встраиваются в приложение. Хеши из аудита 1.8.1 относятся только к файлам той версии.

1. Сверьте [лицензии и уведомления](docs/AUDIT-1.8.1.md#проверка-лицензий) и повторите проверку зависимостей. Проверьте версии пакетов, встроенные заметки на обоих языках и наличие метки `nh-rs-portable.txt` рядом с программой в каждом portable ZIP.
2. Используйте тег `v1.9.0` для согласованной ревизии. Заметки подготовьте из раздела 1.9.0 [журнала изменений](CHANGELOG.md) (`CHANGELOG.md` — русский, `CHANGELOG_EN.md` — английский). При переносе текста в GitHub Releases опустите относительные ссылки переключения языка. Загрузите оба варианта каждого формата из `dist/` и macOS-артефакт `nh-rs-1.9.0-macos-universal.dmg` из CI (workflow «macOS», джоб `package`, артефакт `nh-rs-macos-universal`). Для встроенного обновления нужны точные имена ZIP, AppImage и отдельных BIN/EXE, а также поля `size` и `digest` (`sha256:…`) в GitHub Releases API.
3. Опубликуйте выпуск. Поскольку поддержка macOS является бетой, пометьте релиз как предварительный («Set as a pre-release») либо укажите это в заметках. Убедитесь, что [страница последнего релиза](https://github.com/nh-rust/nh-rs/releases/latest) открывает нужную версию, и проверьте загрузки, которые предлагают скрипты установки Linux и Windows.
