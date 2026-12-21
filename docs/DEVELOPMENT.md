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

Переменные окружения:

- `NH_RS_MOCK_API=1` (или `true`) — `MockMangaApi`, тестовые данные без сети;
- `NH_RS_API_BASE_URL` — переопределение базового URL API;
- `NH_RS_IMAGE_HOSTS` — список зеркал изображений через запятую
  (по умолчанию `https://i1..i4.nhentai.net`); нужно для тестов и разработки
  без сети (например, локальный mock-сервер).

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

Dev-зависимости: `wiremock` (mock HTTP-сервер), `tokio` (runtime для `#[tokio::test]`;
wiremock требует tokio-контекст) и `gpui` с фичей `test-support` (`TestAppContext`
и `#[gpui::test]` для headless UI-тестов). Реальных ключей в тестах и фикстурах нет —
только заведомо фейковые строки (`MOCK_API_KEY`, `TEST_KEY`, `FAKE_KEY`).

Где что проверяется:

| Модуль                | Тесты                                                                  |
| --------------------- | ---------------------------------------------------------------------- |
| `api::client`         | wiremock: 200 / 401 / 403 / 429 ± `Retry-After` / таймаут / отказ соединения / битый JSON / 400 / 422; автоповтор 429 (один раз при `Retry-After` ≤ 5 с — успех после паузы; больше — ошибка без сна); каталог (конверт, параметры запроса), поиск (`/search`, без `per_page`), детали, популярные («голый» массив), random; token bucket (отказ при пустом бакете) |
| `api::models`         | serde: конверт пагинации, «голый» массив, лояльность к недостающим полям, живая форма деталей, фолбэки `display_title` |
| `api::mock`           | пагинация мока, детали, поиск, random, проверка ключа; hook `set_unauthorized` (инъекция 401/403 на контент-эндпоинты, ленивая валидация — этап 6) |
| `api`, `secrets`      | утечки: ключ не попадает в `Debug`/`Display` моделей и ошибок           |
| `secrets::passphrase_file` | круговой age-тест, неверная фраза, minLength, права 0600, отсутствие открытого ключа в файле, удаление |
| `settings`            | serde roundtrip, defaults, атомарная запись; `ThemeSetting` (default — тёмная) |
| `ui::library`         | состояние делегата после загрузки страницы, границы страниц, `gallery_at` текущей страницы; флаг `key_rejected` поднимается только на `Unauthorized` (этап 6) |
| `ui::theme`           | палитры §9 (тёмная/светлая) совпадают со спецификацией; `for_setting` выбирает нужную (этап 6) |
| `images::cache`       | круговой тест памяти, вытеснение по байтам, замена без двойного учёта, SHA-256 имя файла, диск roundtrip |
| `images`              | wiremock: декодирование, кэш памяти (сеть не трогается), загрузка с диска без сети, ротация зеркал при 5xx, 404, битые байты, даунскейл; `load_raw` (этап 9a): исходные байты без декодирования (сеть, диск, 404); юнит: детерминизм `page_url`, распределение по зеркалам |
| `export`              | CBZ roundtrip (чтение zip: имена, байты, `Stored`), санитизация имени (запрещённые символы, хвосты, лимит длины, фолбэк), имя записи, замена существующего архива без мусора, очистка при прерванном экспорте, закрытое состояние, пустой архив, сообщения ошибок (этап 9a) |
| `store`               | закладки/история: круговой тест, лимит и дедупликация истории, `last_page_for`; отслеживание (этап 9b): toggle-круг, дедупликация по `tag_id`, no-op снятия; битый файл любого хранилища → пустой список |
| `ui::followed`        | take-флаги `tag_selected`/`back` забираются один раз; пустое состояние; подписи типов («Автор»/«Группа»/«Тег»); конвертация записи хранилища в `Tag` (этап 9b) |
| `ui::reader`          | высота плейсхолдера из `PageInfo` (пропорции, фолбэк при нулевых размерах); headless UI-тесты (`TestAppContext`): рендер страниц из дискового кэша, загрузка по сети через wiremock (регрессия обёртки `Compat` в `spawn_load`) |

Запуск всего: `cargo test` (127 тестов на этапе 9b).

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

Паттерны ридера и изображений (этап 5):

- Виртуализированный список страниц — **нативный** `gpui::list` (не
  gpui-component `List`): `ListState::new(count, ListAlignment::Top, overdraw)`,
  рендер `(ix, &mut Window, &mut App) -> AnyElement`. Прокрутка —
  `list_state.set_scroll_handler(...)`: `ListScrollEvent.visible_range` —
  диапазон видимых индексов (отсюда предзагрузка).
- Все элементы списка должны иметь **фиксированную высоту**: высота
  плейсхолдера вычисляется из `PageInfo.width/height` × ширина вьюпорта
  (`placeholder_height` в `ui/reader.rs`), картинка — `img(Arc<RenderImage>)`
  внутри бокса той же высоты (`ObjectFit::Contain` по умолчанию).
- `ImageLoader` — `Arc<ImageLoaderHandle>`, один на приложение (поле `AppView`):
  кэш переживает пересоздание экранов. Блокирующая часть —
  `cx.background_executor().spawn(async { ... })` (`Task<T>: Future`, можно
  `.await`); результат — `weak.update(cx, ...)` (у `WeakEntity` возвращает
  `Result`; сущность удалена → no-op, это и есть «отмена» при выходе с экрана).
- Тесты загрузчика: конструктор `ImageLoader::for_tests(hosts, limit, disk_dir)`
  — без мутации окружения (`std::env::set_var` unsafe в edition 2024 и гонится
  параллельными тестами); зеркала — URL wiremock-серверов.
- `tokio::sync::Semaphore` (не `futures::lock` — там нет Semaphore в 0.3);
  фича `sync` у tokio в обычных зависимостях, `rt/macros/net` — dev.
- Мoka ограничивает **число** записей; байтовый лимит — собственный учёт
  (`images::cache::MemoryCache`: счётчик байт + очередь вставки).
  `moka::entry_count()` — eventual (обновляется фоном), для проверок сразу
  после `insert` используйте собственный учёт.

Паттерны headless UI-тестов (этап 5, фича `test-support` у `gpui` в dev-deps):

- `#[gpui::test]` создаёт headless-окно и внедряет `&mut TestAppContext`;
  `cx.add_window_view(|_window, cx| View::new(...))` — окно + view (возвращает
  `Entity` + `VisualTestContext`), `cx.run_until_parked()` — дождаться фоновых
  задач. Спавн внутри конструктора (`cx.spawn` в `cx.new`, как в `ReaderView::new`)
  безопасен: сущность регистрируется в реестре до конца конструктора.
- Первым делом вызывать `cx.update(gpui_component::init)` — иначе компоненты
  паникуют «no state of type Theme exists» (как и в `main`).
- `VisualTestContext::update` принимает **два** аргумента: `(|_, app| ...)`
  (окно + app); у `TestAppContext::update` — один (`|app| ...)`).
- Настоящее I/O (wiremock) под `#[gpui::test]`: сервер живёт на отдельном
  многопоточном tokio `Runtime`, рантайм держат до конца теста и не дропают
  (`mem::forget` — пул соединений reqwest иначе может навесить drop);
  `cx.executor().allow_parking()` — TestScheduler иначе считает пробуждения
  задач из потоков реального I/O (fallback-рантайм async-compat) ошибкой
  недетерминированности.
- Регрессия обёртки `Compat` в `spawn_load`: `reader_loads_pages_over_network` —
  без `async_compat::Compat::new` тест падает «there is no reactor running»
  (проверено мутацией).

Паттерны темы и жизненного цикла ключа (этап 6):

- Цвета не хардкодить: в `render` читать палитру через
  `crate::ui::theme::current_palette(cx)` (роли §9 `AGENTS.md`).
- Смена темы не пересоздаёт экраны: `AppView::apply_theme` — запись в
  `settings.toml` + `set_palette` (GPUI-глобаль) +
  `gpui_component::Theme::change(ThemeMode, None, cx)` (перерисовывает все
  окна). `ThemeMode` у gpui-component 1.0.0 — только `Light`/`Dark`.
- Типы для `App::set_global`/`try_global` должны реализовывать маркерный
  трейт `gpui::Global` (`'static`) — реализуйте его явно
  (`impl gpui::Global for Palette {}`).
- Действия экранов — флаги + `cx.observe` в `AppView` (take/notify): так
  работают «Настройки», смена ключа, выход. Блокирующие операции удаления
  ключа — `cx.background_executor().spawn` (§7).
- Ленивая валидация ключа: контент-экраны поднимают флаг `key_rejected` на
  `ApiError::Unauthorized`; `AppView` удаляет ключ (`secrets::delete_stored_key`
  в фоне) и возвращает на Onboarding с уведомлением. Для тестов —
  `MockMangaApi::set_unauthorized(true)`.

## Релизные артефакты (§10 `AGENTS.md`, этап 10)

Релиз-профиль задан в `Cargo.toml` (`lto = "thin"`, `codegen-units = 1`,
`strip = true`). Все команды — из корня репозитория.

### Общий шаг: релиз-сборка

```bash
cargo build --release   # target/release/nh-rs
```

### Linux: deb

```bash
cargo install cargo-deb   # один раз
cargo deb                 # target/release/deb/nh-rs_0.1.0_amd64.deb
```

Метаданные пакета — в `[package.metadata.deb]` (`Cargo.toml`): бинарник,
desktop-файл (`assets/nh-rs.desktop`) и иконка (`assets/logo.png`).

Зависимости вычисляются автоматически (`depends = "$auto"`) через
`dpkg-shlibdeps`: на Debian/Ubuntu установите пакет `dpkg-dev`, иначе
пакет соберётся без поля `Depends` (на машине разработчика — Arch Linux —
`dpkg-shlibdeps` нет, и deb собран именно без зависимостей; фактические
`NEEDED` бинарника: libc6, libgcc-s1, libxcb1, libxkbcommon0,
libxkbcommon-x11-0, libdbus-1-3 — на целевой системе эти библиотеки
должны быть установлены, см. «Системные зависимости»).

### Linux: AppImage

Инструменты скачиваются один раз (нужен доступ к GitHub):

```bash
mkdir -p /tmp/appimage-tools
curl -sL -o /tmp/appimage-tools/appimagetool \
  https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
curl -sL -o /tmp/appimage-tools/linuxdeploy \
  https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
chmod +x /tmp/appimage-tools/appimagetool /tmp/appimage-tools/linuxdeploy
```

Сборка (проверено на Arch Linux, 2026-12-21). Важные детали:

- имя каталога AppDir должно совпадать с именем приложения (`nh-rs`);
- desktop-файл кладётся в `usr/share/applications/` — linuxdeploy ищет его
  именно там (в корне AppDir не находит);
- `.DirIcon` — обязательный симлинк на иконку в корне AppDir;
- `--appimage-extract-and-run` нужен на системах без FUSE (CI, контейнеры).

```bash
APPDIR=/tmp/appimage-build/nh-rs
rm -rf /tmp/appimage-build
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/512x512/apps"
cp target/release/nh-rs "$APPDIR/usr/bin/"
cp assets/nh-rs.desktop "$APPDIR/usr/share/applications/"
cp assets/logo.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/nh-rs.png"
ln -sf nh-rs.png "$APPDIR/.DirIcon"

cd /tmp/appimage-build
LINUXDEPLOY_OUTPUT_VERSION=0.1.0 /tmp/appimage-tools/linuxdeploy \
  --appimage-extract-and-run --appdir nh-rs --output appimage
# Артефакт: /tmp/appimage-build/nh-rs-0.1.0-x86_64.AppImage
```

linuxdeploy бандлит в AppImage NEEDED-библиотеки бинарника (libxkbcommon,
libxcb, libdbus-1, libsystemd и т. п.) с rpath `$ORIGIN`; `AppRun` создаётся
симлинком на бинарник. Динамически загружаемые библиотеки (fontconfig,
wayland, vulkan — GPUI открывает их через `dlopen`) берутся из системы,
то есть на целевой машине стек из «Системных зависимостей» нужен.

Проверка: `NH_RS_MOCK_API=1 ./nh-rs-0.1.0-x86_64.AppImage` — приложение
запускается (проверено smoke-тестом в mock-режиме).

- Flatpak-пакет на машине разработчика не собран: нет `flatpak-builder`
  и прав на установку. Для сборки нужны `flatpak` + `flatpak-builder`
  и manifest-файл (не входил в объём этапа).

### Linux: portable-zip

```bash
packaging/make-zip.sh   # dist/nh-rs-0.1.0-linux-x86_64.zip
```

### Windows: exe + NSIS-установщик

Требуется машина с Windows и toolchain `x86_64-pc-windows-msvc`
(Visual Studio Build Tools + Windows SDK — раздел 10 `AGENTS.md`):

```powershell
cargo build --release                                  # target\release\nh-rs.exe
# portable-zip: запакуйте бинарник, LICENSE и README.md в архив
makensis packaging\windows\nh-rs.nsis                  # nh-rs-0.1.0-setup-x64.exe
```

Скрипт NSIS ставит приложение в `$LOCALAPPDATA\Programs\nh-rs` (без прав
администратора), создаёт ярлыки и запись удаления. Иконка установщика —
опционально: соберите `nh-rs.ico` из `assets/logo.png`
(`magick assets/logo.png -define icon:auto-resize=256,128,64,48,32 nh-rs.ico`)
и раскомментируйте `MUI_ICON` в скрипте.

**Сборка на машине разработчика (Linux) не проверялась** — на Windows нет
машины; скрипт и команды приведены по документации NSIS и требуют проверки
на целевой системе.

## Типичные проблемы

- **Не находится fontconfig/wayland/xkbcommon при сборке** — установите dev-пакеты
  из раздела «Системные зависимости» для своего дистрибутива.
- **Конфликт версий gpui/gpui-component** — сверьте Cargo.toml крейта `gpui-component`
  с версией `gpui`; при нерешаемом конфликте спросите пользователя.
- **Keyring на Linux возвращает ошибку** — не запущен провайдер Secret Service
  (GNOME Keyring/KWallet) или недоступен D-Bus; см. `docs/SECURITY.md`.