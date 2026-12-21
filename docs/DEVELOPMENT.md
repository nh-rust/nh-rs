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

## Тесты

Dev-зависимости: `wiremock` (mock HTTP-сервер) и `tokio` (runtime для `#[tokio::test]`;
wiremock требует tokio-контекст). Реальных ключей в тестах и фикстурах нет — только
заведомо фейковые строки (`MOCK_API_KEY`, `TEST_KEY`, `FAKE_KEY`).

Где что проверяется:

| Модуль                | Тесты                                                                  |
| --------------------- | ---------------------------------------------------------------------- |
| `api::client`         | wiremock: 200 / 401 / 403 / 429 ± `Retry-After` / таймаут / отказ соединения / битый JSON / 400 / 422; каталог (конверт, параметры запроса), поиск (`/search`, без `per_page`), детали, популярные («голый» массив), random; token bucket (отказ при пустом бакете) |
| `api::models`         | serde: конверт пагинации, «голый» массив, лояльность к недостающим полям, живая форма деталей, фолбэки `display_title` |
| `api::mock`           | пагинация мока, детали, поиск, random, проверка ключа                  |
| `api`, `secrets`      | утечки: ключ не попадает в `Debug`/`Display` моделей и ошибок           |
| `secrets::passphrase_file` | круговой age-тест, неверная фраза, minLength, права 0600, отсутствие открытого ключа в файле, удаление |
| `settings`            | serde roundtrip, defaults, атомарная запись                             |
| `ui::library`         | состояние делегата после загрузки страницы, границы страниц, `gallery_at` текущей страницы |

Запуск всего: `cargo test` (53 теста на этапе 4).

### Проверка Windows-веток без Windows-машины

Код под `cfg(target_os)` обязан компилироваться на обеих ОС. На Linux-машине без
Windows-тулчейна:

- `cargo check --target x86_64-pc-windows-gnu` требует `mingw-w64-gcc` (не входит
  в системные пакеты Arch/Ubuntu по умолчанию);
- альтернатива — ручной review: все match'и по типам с cfg-ветками
  (`SecretBackend`) должны быть исчерпывающи на каждой ОС
  (пара `#[cfg(target_os = "linux")]` / `#[cfg(not(target_os = "linux"))]`).

Факт проверки фиксируется в `PROGRESS.md` («Windows не проверено», если тулчейна нет).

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
3. Блокирующие операции (keyring, age, декодирование) — фоновый executor; reqwest —
   через `async_compat::Compat` (см. `docs/ARCHITECTURE.md`).

Паттерны GPUI 0.3 (выучены на этапе 2, иначе не компилируется):

- Spawn — **асинхронное замыкание**: `cx.spawn(async move |this, cx| { ... }).detach()`,
  никогда не замыкание, возвращающее async-блок. Захваты должны быть `'static`:
  `&mut Window` не захватывать (копируйте нужные данные до spawn).
- Поля ввода (`InputState::new(window, cx)`) требуют `&mut Window` — создавайте их
  лениво в `Render::render`, тогда конструктор экрана не зависит от окна и entity
  можно пересоздавать (например, при смене бэкенда хранилища).
- Связь экранов — `cx.observe(&entity, handler).detach()` в конструкторе корневого
  вида; обработчик получает `&mut Root`, сущность и контекст. Для мутации чужого
  состояния используйте `entity.update(cx, ...)`, а не `read(...)` + take.
- Кнопки gpui-component: `Button::primary()` требует `use gpui_component::button::ButtonVariants as _;`,
  `Button::disabled()` — `use gpui_component::Disableable as _;`.
- Корень окна — `Root::new(view, window, cx)` из `gpui_component::Root`.

Паттерны gpui-component `List` (выучены на этапе 3):

- Элементы: `ListItem` — `gpui_component::list::ListItem` (модуля `list_item` в
  реэкспортах нет); `IndexPath` — `gpui_component::IndexPath`; `v_flex`/`h_flex` —
  `gpui_component::{v_flex, h_flex}` (реэкспорт `gpui_base`).
- Список: `ListState::new(delegate, window, cx)` (нужно `&mut Window` — создавайте
  лениво в `render`); `.searchable(true)` добавляет встроенное поле поиска,
  `.selectable(true)` — выбор; элемент — `gpui_component::list::List::new(&state)`.
- Все элементы списка должны быть **одной высоты** (задавайте `.h(ROW_HEIGHT)`);
  делегат: `items_count`, `render_item(IndexPath, ...)`, `perform_search(&str, ...) -> Task<()>`,
  `set_selected_index`, `item_accessibility_label`.
- События списка — через `cx.subscribe(&list_entity, handler)`: обработчик
  `(this, Entity<ListState<D>>, &ListEvent, &mut Context<Self>)` — **4 аргумента,
  без `&mut Window`** (`Context::subscribe` не принимает окно).
- Доступ к делегату: `list_state.delegate()` / `delegate_mut()` (публичные).
- В тест-модулях не используйте `use super::*` при наличии GPUI-импортов в
  родительском модуле: макросы `#[test]` упираются в recursion limit. Импортируйте
  точечно (`use super::GalleryDelegate;`).

## Типичные проблемы

- **Не находится fontconfig/wayland/xkbcommon при сборке** — установите dev-пакеты
  из раздела «Системные зависимости» для своего дистрибутива.
- **Конфликт версий gpui/gpui-component** — сверьте Cargo.toml крейта `gpui-component`
  с версией `gpui`; при нерешаемом конфликте спросите пользователя.
- **Keyring на Linux возвращает ошибку** — не запущен провайдер Secret Service
  (GNOME Keyring/KWallet) или недоступен D-Bus; см. `docs/SECURITY.md`.