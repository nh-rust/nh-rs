# Разработка

## Системные зависимости

### Linux (разработка)

Нужны dev-пакеты для Wayland/X11, xkbcommon, fontconfig, Vulkan. OpenSSL не нужен (rustls).
Список взят из документации GPUI (проверено на Ubuntu 24.04):

```bash
# Debian / Ubuntu
sudo apt update
sudo apt install build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1

# Fedora
sudo dnf install gcc pkgconf-pkg-config fontconfig-devel \
  wayland-devel libxkbcommon-devel libxcb-devel libxkbcommon-x11-devel \
  vulkan-loader

# Arch Linux
sudo pacman -Syu --needed gcc pkgconf fontconfig \
  wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader
```

> На машине разработчика (Arch Linux, rolling) `cargo build` с `gpui` прошёл без
> дополнительных установок: нужные библиотеки уже присутствовали в системе.

### Windows (разработка)

- Toolchain `x86_64-pc-windows-msvc`, Visual Studio Build Tools, Windows SDK.
- Остальные требования — по документации выбранной версии GPUI:

```
Visual Studio 2022 Build Tools (или Community) с workload «Desktop development with C++»
MSVC C++ build tools для целевой архитектуры
Windows 10 или Windows 11 SDK
```

## Сборка и запуск

```bash
cargo build          # debug-сборка
cargo run            # запуск приложения
cargo build --release
```

## Проверки

Перед каждым коммитом:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo tree -d        # дублей gpui быть не должно
```

## Версии GPUI

GPUI до 1.0 и ломает API между версиями — крейты пиноятся точно (`=x.y.z`).
`gpui` и `gpui_platform` обновляются только парой.

| Крейт            | Версия   | Примечание                                  |
| --------------- | -------- | ------------------------------------------- |
| `gpui`           | `=0.3.0`   | ядро; обновляется строго парой с `gpui_platform`                |
| `gpui_platform`  | `=0.3.0`   | только цели Linux/Windows; фичи `font-kit, wayland, runtime_shaders, x11` |
| `gpui-component` | `=1.0.0`   | longbridge/gpui-kit; требует `gpui =0.3.0` (фича `gpui-pre`)    |
| `gpui-kit-assets`| `=1.0.0`   | бандл иконок Lucide (`bundled`); нужен компонентам с иконками   |

Версии подтверждены на этапе 1 (spike): `gpui-component` 1.0.0 в Cargo.toml пинит
`gpui = "=0.3.0"`, его dev-зависимости используют `gpui_platform` 0.3.0 с теми же
фичами. `cargo tree -d` — единственная версия `gpui` в дереве: 0.3.0.

Правила использования `gpui-component`:

- `gpui_component::init(cx)` вызывать один раз при старте, до любых компонентов.
- Корнем окна должен быть `Root` из `gpui_component::Root`:
  `cx.new(|cx| Root::new(view, window, cx))`.
- Приложение строится как `gpui_platform::application().with_assets(gpui_kit_assets::Assets)`;
  без `Assets` иконки компонентов (например, глаз у маскированного ввода) отрисуются пустыми.

После любого изменения зависимостей: `cargo tree -d` — дублей `gpui` быть не должно.
При конфликте версий экосистемы — спросить пользователя.

## Как добавить эндпоинт API

1. Описать модель ответа в `src/api/models.rs` (serde).
2. Добавить метод в трейт `MangaApi` (`src/api/mod.rs`) и реализацию в `src/api/client.rs`.
3. Обновить мок `MockMangaApi` и интеграционные тесты (wiremock).
4. Синхронизировать `docs/API.md`.

## Как добавить экран UI

1. Создать модуль в `src/ui/`.
2. Состояние экрана — entity; изменения только через `cx.spawn` + `entity.update(...)`.
3. Блокирующие операции — `cx.background_executor().spawn(...)`; reqwest — через
   `async_compat::Compat` (см. `docs/ARCHITECTURE.md`).

## Типичные проблемы

- **Не находится fontconfig/wayland/xkbcommon при сборке** — установите dev-пакеты
  из раздела «Системные зависимости» для своего дистрибутива.
- **Конфликт версий gpui/gpui-component** — сверьте Cargo.toml крейта `gpui-component`
  с версией `gpui`; при нерешаемом конфликте спросите пользователя.
- **Keyring на Linux возвращает ошибку** — не запущен провайдер Secret Service
  (GNOME Keyring/KWallet) или недоступен D-Bus; см. `docs/SECURITY.md`.