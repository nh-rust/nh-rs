# Разработка

[English version](DEVELOPMENT_EN.md)

Пошаговые инструкции по установке зависимостей, сборке и упаковке:
[BUILD.md](../BUILD.md) — [Linux](../BUILD.md#linux) и [Windows](../BUILD.md#windows).
Окружение и результаты проверок: [TEST_MACHINE.md](TEST_MACHINE.md).

## Системные зависимости

### Linux (разработка)

Нужны dev-пакеты для Wayland/X11, xkbcommon, fontconfig, Vulkan и GLib/GIO. OpenSSL не нужен (rustls).
Пакеты GPUI дополнены зависимостями GSettings:

```bash
# Debian / Ubuntu
sudo apt update
sudo apt install build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 \
  libdbus-1-dev libfreetype-dev libglib2.0-dev gsettings-desktop-schemas dconf-gsettings-backend

# Fedora
sudo dnf install gcc pkgconf-pkg-config fontconfig-devel \
  wayland-devel libxkbcommon-devel libxcb-devel libxkbcommon-x11-devel \
  vulkan-loader dbus-devel freetype-devel glib2-devel gsettings-desktop-schemas dconf

# Arch Linux
sudo pacman -Syu --needed gcc pkgconf fontconfig \
  wayland libxkbcommon libxcb libxkbcommon-x11 vulkan-icd-loader dbus freetype2 \
  glib2-devel gsettings-system-schemas dconf
```

> На машине разработчика (Arch Linux, rolling) `cargo build` с `gpui` прошёл без
> дополнительных установок: нужные библиотеки уже присутствовали в системе.

### Windows (разработка)

- Toolchain `x86_64-pc-windows-msvc`, Visual Studio Build Tools, Windows SDK.
- Для Windows `build.rs` через `embed-resource` 3.0.12 компилирует
  `assets/nh-rs.rc`. Иконка должна иметь ID `1`: его ищет GPUI в ресурсах EXE.
  Установщики используют ту же `assets/nh-rs.ico`. Для [MSI](../BUILD.md#msi)
  скрипт подключает `WixToolset.UI.wixext` той же версии, что и WiX CLI.
- Остальные требования — по документации выбранной версии GPUI:

```
Visual Studio 2022 Build Tools (или Community) с workload «Desktop development with C++»
MSVC C++ build tools для целевой архитектуры
Windows 10 или Windows 11 SDK
```

### macOS (разработка)

- Нативная сборка возможна только на macOS (Xcode Command Line Tools);
  скрест-сборка с Linux/Windows нерентабельна — `ring` и `cc` требуют SDK
  macOS (итог спика M0, `docs/plan.md`).
- Проверка и сборка — в CI (`.github/workflows/macos.yml`, нативные
  `macos-latest`-раннеры): джоб `check` выполняет `cargo check` для
  `aarch64-apple-darwin` и `x86_64-apple-darwin`, джоб `package` запускает
  `packaging/build-macos.sh` и выгружает `dist/nh-rs-<версия>-macos-universal.dmg`
  артефактом `nh-rs-macos-universal` (хранение 30 дней).
- macOS-специфичные зависимости в `Cargo.toml`: `keyring` с `apple-native`
  (Keychain) и `reqwest` с `system-proxy` (системный HTTP/HTTPS-прокси).
- Трей, автозапуск и portable-обновления на macOS — no-op (`platform`-модули
  в `src/desktop/tray.rs`, `src/desktop/autostart.rs` и
  `src/updates/portable.rs`); `tray_available()`
  возвращает `false`, пункты Settings скрыты (этап M1).

## Сборка и запуск

Определение системной локали выполняется через `sys-locale`; в настройках
выбираются `system`, `russian` или `english`. Переводы статических строк находятся
в `src/ui/i18n.rs`; для динамических сообщений `tr_format!` принимает два полных
шаблона и общие аргументы. Ошибки и статусы экранов переводятся при отображении,
чтобы прежние сообщения обновлялись при смене языка.
Веб-словарь `labels` находится в `src/local_web/web/app.js` и содержит обе
локали. До подключения используется язык браузера (русский или английский),
после подключения — язык приложения на ПК.

```bash
cargo build          # debug-сборка
cargo run            # запуск приложения
cargo build --release
```

Для сборки с локальным веб-доступом и проверки модуля:

```bash
cargo build --features local-web
cargo test --features local-web
cargo clippy --features local-web --all-targets -- -D warnings
```

Обычная сборка без `--features local-web` не компилирует сервер, веб-ресурсы
и QR-код. Отдельная сборка фронтенда не нужна: HTML, CSS и JS встраиваются
из `src/local_web/web/`. Cargo по умолчанию собирает `minimum`, а релизные
скрипты без флага варианта собирают `minimum` и `local-web`.

Для `cargo build`, `cargo run` и `cargo test` Cargo сохраняет номера строк
в коде nh-rs для трассировок стека и отключает отладочную информацию для
зависимостей. Если нужны значения локальных переменных в отладчике, временно
замените `debug = "line-tables-only"` на `debug = 2` в `[profile.dev]`.
Для отладки зависимостей также уберите переопределение `[profile.dev.package."*"]`.
При смене профиля Cargo пересобирает затронутые пакеты.

В dev и test семь библиотек декодирования и преобразования пикселей собираются с `opt-level = 2`, `fast_image_resize` — с `3`. Это ускоряет чтение страниц при разработке, но усложняет пошаговую отладку внутри этих библиотек. Для такой отладки временно уберите у нужного пакета переопределение `opt-level` и включите отладочную информацию. Проверки переполнения и `debug_assertions` сохранены. При обновлении `image` проверьте имена транзитивных пакетов в `Cargo.toml`. [Сравнение профилей](AUDIT-1.8.1.md#5-сборка-и-проверка-приложения).

В `image` явно включены JPEG, PNG, GIF и WebP. GPUI добавляет свои форматы,
но кодировщик AVIF (`ravif` и `rav1e`) больше не компилируется. Чтобы увидеть
время сборки каждого пакета, используйте `cargo build --locked --timings`:
отчёт находится в `target/cargo-timings/cargo-timing.html`. См. [сравнение
чистых сборок до и после оптимизации](BUILD_BENCHMARK.md).

В `fast_image_resize` включена `only_u8x4`: `ImageLoader` преобразует страницы в RGBA8 до вызова `resize_to_width`. При изменении типа входных или выходных пикселей проверьте совместимость этой функции. [Замеры и проверка результата](AUDIT-1.8.1.md#уменьшение-страниц-rgba8).

Jiff 1.x определяет системный часовой пояс и смещение на дату публикации или комментария. В Linux для именованных зон нужна база `tzdata`, для Windows включена `tzdb-bundle-platform`. Тесты используют фиксированные смещения и пять именованных зон.
См. [оценку замены `chrono` и команды для сравнения с Jiff](AUDIT-1.8.1.md#оценка-замены-chrono).

При проверке зависимостей учитывайте целевую ОС и `build.rs`. Для Windows `embed-resource` компилирует ресурсы приложения, хотя `cargo machete --with-metadata` отмечает пакет как неиспользуемый. На Linux обе сборки 1.8.2 используют `zbus` 5.19.2 и 6.10.0, а также `zvariant` 5.15.2. В `Cargo.lock` остаётся `zbus` 4.4.0 через неактивный `secret-service`. При обновлении сверяйте [активные графы и предварительные записи RustSec](AUDIT-1.8.1.md#финальная-проверка-linux).

Переменные окружения:

- `NH_RS_MOCK_API=1` (или `true`) — `MockMangaApi` для запросов API. Для автономного теста изображений отдельно задайте `NH_RS_IMAGE_HOSTS` и `NH_RS_PREVIEW_HOSTS` с адресом своего тестового сервера или заполните изолированный кэш;
- `NH_RS_API_BASE_URL` — переопределение базового URL API;
- `NH_RS_IMAGE_HOSTS` — список зеркал изображений через запятую
  (по умолчанию `https://i1..i4.nhentai.net`); нужно для тестов и разработки
  без сети (например, локальный mock-сервер).
- `NH_RS_PREVIEW_HOSTS` — отдельный список зеркал для обложек и миниатюр;
  если задан только `NH_RS_IMAGE_HOSTS`, для превью используется тот же список.

## Проверки

Перед каждым коммитом:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
cargo tree -d        # дублей gpui быть не должно
```

### Лицензии зависимостей

В [deny.toml](../deny.toml) задан список разрешённых SPDX-выражений. Для проверки с заполненным локальным кэшем Cargo и базой бюллетеней (`cargo-deny` 0.22.3):

```bash
cargo deny --frozen check
cargo deny --frozen --features local-web check
```

Для получения актуальных данных используйте `--locked` вместо `--frozen`. Основная проверка проходит без фильтра платформы и включает сборочные и тестовые зависимости. `--target` дополнительно ограничивает граф: тогда возможны предупреждения о неиспользованных разрешениях для других платформ.

При обновлении сверяйте выражения в манифестах и файлы лицензий. В `OR` достаточно разрешённой альтернативы, в `AND` обязательны все части. Разрешения MPL и CDLA привязаны к точным версиям. Перед распространением отдельно проверьте комплект уведомлений, текстов лицензий и доступность соответствующих исходников. [Обоснование и проверки](AUDIT-1.8.1.md#проверка-лицензий).

## Тесты

В тестах боковой панели используйте `sidebar_app` из `src/ui/shelf.rs`. Он передаёт в `AppView::with_resources` тестовый API, режим `session`, загрузчик без дискового кэша, пустую историю и отключённый каталог офлайн-копий. Обычный `AppView::new` читает профиль и может запустить загрузку миниатюры последней работы. Внешний поток Tokio нарушает требования тестового планировщика GPUI. Для проверки самого запуска по-прежнему нужна отдельная учётная запись.

Для экспериментов с локальными настройками на Linux задайте отдельные `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME` и `XDG_STATE_HOME` до запуска Cargo. Для каждой копии исходников используйте собственный `--target-dir`: одинаковые имя и версия пакета могут привести к повторному запуску тестового бинарника другой копии. Для проверки интерфейса подготовьте отдельный `HOME` и тестовый `settings.toml` с `secret_backend = "session"`, отключите доступ к пользовательской шине D-Bus. `NH_RS_MOCK_API` не изолирует настройки или системное хранилище.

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
| `ui::library`         | состояние делегата после загрузки страницы, границы страниц, ввод номера и `gallery_at` текущей страницы; флаг `key_rejected` поднимается только на `Unauthorized` |
| `ui::input`           | общая обработка фокуса однострочных полей: Enter и клик за пределами снимают фокус |
| `ui::scale`           | размеры темы и вычисляемых элементов меняются при масштабах 100/125/150% |
| `ui::theme`           | палитры §9 (тёмная/светлая) совпадают со спецификацией; `for_setting` выбирает нужную |
| `images::cache`       | круговой тест памяти, вытеснение по байтам, замена без двойного учёта, SHA-256 имя файла, диск roundtrip |
| `images`              | wiremock: декодирование, кэш памяти (сеть не трогается), загрузка с диска без сети, ротация зеркал при 5xx, 404, битые байты, даунскейл; `load_raw` (этап 9a): исходные байты без декодирования (сеть, диск, 404); юнит: детерминизм `page_url`, распределение по зеркалам |
| `export`              | CBZ roundtrip (чтение zip: имена, байты, `Stored`), санитизация имени (запрещённые символы, хвосты, лимит длины, фолбэк), имя записи, замена существующего архива без мусора, очистка при прерванном экспорте, закрытое состояние, пустой архив, сообщения ошибок (этап 9a) |
| `store`               | закладки/история: круговой тест, лимит и дедупликация истории, `last_page_for`; отслеживание (этап 9b): toggle-круг, дедупликация по `tag_id`, no-op снятия; битый файл любого хранилища → пустой список |
| `ui::followed`        | take-флаги `tag_selected`/`back` забираются один раз; пустое состояние; подписи типов («Автор»/«Группа»/«Тег»); конвертация записи хранилища в `Tag` (этап 9b) |
| `ui::reader`          | высота плейсхолдера из `PageInfo` (пропорции, фолбэк при нулевых размерах); headless UI-тесты (`TestAppContext`): рендер страниц из дискового кэша, загрузка по сети через wiremock (регрессия обёртки `Compat` в `spawn_load`) |

Запуск всего: `cargo test`. Аккаунтные запросы проверяются через wiremock; распаковка и замена portable-файлов — во временных каталогах. Для чтения portable ZIP используется `zip` с Deflate через `flate2`/`zlib-rs`; временные файлы создаёт `tempfile` на обеих платформах.

### Нативная проверка Windows 1.8.1

В отдельной тестовой учётной записи Windows откройте Developer PowerShell x64. [Задание для агента](AUDIT-WINDOWS-1.8.1.md) описывает подготовку, [запуск сценария](../packaging/windows/audit-1.8.1.ps1) и ручные проверки. Итоги автоматического прогона сохраняются в `target\audit-181\windows-*\summary.txt`. Для запуска изолированной копии недостаточно переопределить `APPDATA`: приложение использует Windows Known Folders и Credential Manager.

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

- При старте вызывайте `ui::theme::init_components(cx)`: он выбирает шрифты
  и один раз вызывает `gpui_component::init(cx)` до создания виджетов.
- Корнем окна должен быть `Root` из `gpui_component::Root`:
  `cx.new(|cx| Root::new(view, window, cx))`.
- Приложение строится как `gpui_platform::application().with_assets(ui::Assets)`;
  `ui::Assets` объединяет стандартные иконки компонентов (например, глаз у маскированного ввода) и дополнительные иконки страницы манги.

После любого изменения зависимостей: `cargo tree -d` — дублей `gpui` быть не должно.
При конфликте версий экосистемы — спросить пользователя.

Для иконок меню трея используется тот же `resvg` 0.49, что и для GPUI: SVG-контуры из `src/desktop/tray.rs` преобразуются в PNG для Linux и RGBA для Windows.

## Как добавить эндпоинт API

1. Описать модель ответа в `src/api/models.rs` (serde).
2. Добавить метод в трейт `MangaApi` (`src/api/mod.rs`) и реализацию в `src/api/client.rs`.
3. Обновить мок `MockMangaApi` и интеграционные тесты (wiremock).
4. Синхронизировать `docs/API.md` и `docs/API_EN.md`.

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
- `ImageLoaderHandle` — `Arc<ImageLoader>`, один на приложение (поле `AppView`):
  кэш переживает пересоздание экранов. Блокирующая часть —
  `cx.background_executor().spawn(async { ... })` (`Task<T>: Future`, можно
  `.await`); результат — `weak.update(cx, ...)`. `ReaderView::loading` хранит задачи, чтобы освобождение экрана отменяло оставшуюся работу. Не вызывайте `detach` для этих задач.
- Тесты загрузчика: конструктор `ImageLoader::for_tests(hosts, limit, disk_dir)`
  — без мутации окружения (`std::env::set_var` unsafe в edition 2024 и гонится
  параллельными тестами); зеркала — URL wiremock-серверов.
- `tokio::sync::Semaphore` (не `futures::lock` — там нет Semaphore в 0.3);
  обычная сборка запрашивает `sync` и `time`. `local-web` добавляет `rt`,
  `net` и `macros`. Тестам нужны `rt-multi-thread` (включает `rt`),
  `macros`, `net` и `io-util` для чтения и записи в сокеты.
- `images::cache::MemoryCache` ограничивает байты и число записей в очереди вставки. Moka индексирует слабые ссылки. В тестах сразу после `insert` проверяйте очередь и `Weak::upgrade()`: `moka::entry_count()` обновляется с задержкой.
- `AppView::open_reader` передаёт `ReaderView::new` снимок `Settings`. В тестах ридера передавайте настройки напрямую. Для замеров с записью используйте временные файлы с явными путями. Копии проекта с дополнительными тестами собирайте с отдельным `--target-dir`. Для запусков на Linux изолируйте `XDG_CONFIG_HOME`, `XDG_DATA_HOME` и `XDG_CACHE_HOME` до запуска Cargo и дочерних процессов.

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
- Боковые кнопки мыши приходят в корневой элемент как
  `MouseButton::Navigate(NavigationDirection::Back/Forward)` и меняют два
  стека истории `AppView`.
- Масштаб интерфейса задаёт `ui::scale`: `Settings::ui_scale` обновляет
  `gpui_component::Theme::font_size`, откуда Root устанавливает `rem` при
  отрисовке; вычисляемые размеры используют `ui::scale::scaled_px`. После смены
  темы масштаб повторно применяется к новой теме.
- `ui::input` задаёт общую обработку фокуса однострочных полей: Enter после
  штатной обработки события снимает фокус, а ЛКМ за границами активного поля
  скрывает курсор и обводку. Поиск и валидация продолжают обрабатывать Enter.

## Релизные артефакты (§10 `AGENTS.md`, этап 10)

Полная инструкция с примерами манифестов [Flatpak](../BUILD.md#flatpak)
и [WiX для MSI](../BUILD.md#msi) — в [BUILD.md](../BUILD.md).

Релиз-профиль задан в `Cargo.toml` (`lto = "fat"`, `opt-level = 3`,
`codegen-units = 1`, `strip = true`). Полный LTO уменьшает размер исполняемых файлов, но увеличивает время финальной компиляции. Все команды — из корня репозитория.

### Общий шаг: релиз-сборка

Версия приложения берётся из `Cargo.toml`. Для нового выпуска сверяйте
`Cargo.lock` и метаданные AppStream. Скрипт Windows передаёт версию в NSIS и WiX. Добавьте раздел
`## [номер версии] - YYYY-MM-DD` в `CHANGELOG.md` и `CHANGELOG_EN.md`
с заголовками `###` и одним пунктом на строку: раздел встраивается в настройки
на выбранном языке. Проверка обновлений
сравнивает версии по SemVer. Теги, имена файлов и метаданные ассетов описаны
в разделе [«Публикация на GitHub»](../BUILD.md#публикация-на-github).

Оба скрипта кладут готовые файлы с номером версии в `dist/` в корне проекта.
По умолчанию собираются оба варианта каждого формата. Выбрать один можно флагами
`--minimum` / `--local-web` на Linux и `-Minimum` / `-LocalWeb` на Windows.
`target/` используется для компиляции. Укажите только форматы, для которых
установлены инструменты (см. [BUILD.md](../BUILD.md)).

```bash
bash packaging/build-linux.sh bin zip deb appimage flatpak
```

```powershell
.\packaging\windows\build.bat -Zip -Nsis -Msi
```

`packaging/windows/build.bat` находит Visual Studio Build Tools через
`vswhere.exe`, загружает x64 MSVC-окружение (`VsDevCmd.bat`) и проверяет
доступность `link.exe` перед запуском PowerShell-сборщика. Это позволяет
собирать из обычного PowerShell; `build.ps1` напрямую требует Developer
PowerShell for VS.

Артефакты macOS собирает `packaging/build-macos.sh` (на macOS или в CI-джобе
`package`): релиз-сборка двух darwin-таргетов, universal-бинарник через
`lipo` (контроль `lipo -archs` = «arm64 x86_64»), bundle `.app` с иконкой из
`assets/logo.png` (sips/iconutil) и `Info.plist` из `packaging/macos/Info.plist`,
ad-hoc-подпись (`codesign --sign -`), `.dmg` через `hdiutil` (UDZO, симлинк
«Applications»). Результат — `dist/nh-rs-<версия>-macos-universal.dmg`.
Сборка только ядра (`--no-default-features`, без `local-web`). Подпись
не сертифицирована Apple: пользователю нужен обход Gatekeeper
(см. [USER_GUIDE.md](USER_GUIDE.md)).

Для [DEB](../BUILD.md#deb) на Arch используется Docker с Debian 13 amd64,
на Debian/Ubuntu — локальный `dpkg-dev`. Режимы `deb-docker` и `deb-native`
позволяют выбрать способ явно. Обе сборки проверяют `Depends` до переноса
пакета в `dist/`. Кэш контейнера — `target/deb-docker/`, отдельно от Arch.
Для [AppImage](../BUILD.md#appimage) недостающий `linuxdeploy` загружается
через curl в `target/appimage-tools/`.

## Типичные проблемы

- **Не находится fontconfig/wayland/xkbcommon при сборке** — установите dev-пакеты
  из раздела «Системные зависимости» для своего дистрибутива.
- **Конфликт версий gpui/gpui-component** — сверьте Cargo.toml крейта `gpui-component`
  с версией `gpui`; при нерешаемом конфликте спросите пользователя.
- **Keyring на Linux возвращает ошибку** — не запущен провайдер Secret Service
  (GNOME Keyring/KWallet) или недоступен D-Bus; см. `docs/SECURITY.md`.
- **Приложение не открывается на macOS (Gatekeeper)** — сборка не сертифицирована
  Apple: откройте через контекстное меню («Открыть») или выполните
  `xattr -dr com.apple.quarantine /Applications/nh-rs.app`;
  см. [USER_GUIDE.md](USER_GUIDE.md).
- **Трей Linux недоступен** — нужна панель со StatusNotifierItem/AppIndicator в пользовательской D-Bus-сессии. Для `ksni` не нужны GTK или libappindicator. У Flatpak автозапуск зависит от портала Background; у `local-web` фоновое копирование на Wayland — от поддержки data control композитором.

## Установка последнего Linux-релиза
`bash packaging/install-linux.sh` загружает метаданные GitHub Releases и предлагает DEB, AppImage, portable ZIP или Flatpak. Для другого репозитория можно задать `NH_RS_REPO=owner/repo`. Нужны `curl` и Python 3; DEB/ZIP требуют `sudo` для установки runtime-библиотек, Flatpak — установленный CLI. На Debian и Ubuntu ставятся пакеты XCB, xkbcommon, D-Bus, GLib, Vulkan, fontconfig и Wayland; в DEB зависимости также указаны в метаданных пакета. На Arch Linux, Manjaro и EndeavourOS используются соответствующие пакеты pacman. Остальные дистрибутивы пока не поддерживаются установщиком автоматически. Скрипт проверяет пути ZIP перед распаковкой. Для AppImage и ZIP он создаёт отдельные `.desktop`-ярлыки в `$XDG_DATA_HOME/applications` (по умолчанию `~/.local/share/applications`) с абсолютным путём запуска и устанавливает иконку из `assets/`, если она доступна. DEB и Flatpak поставляют ярлыки в пакетах.
## Подключение и проверка прокси

`reqwest 0.12` использует `rustls-tls`, `json` и `socks`; на Windows и macOS включён `system-proxy`. `uuid` задаёт отдельные идентификаторы записей паролей в keyring. Тесты подключения запускают локальные прокси и не обращаются к nhentai. Для проверки интерфейса без реального контента используйте `NH_RS_MOCK_API=1`.

`HeaderValue` доступен через `reqwest::header`, запрос локального сервера — через `hyper::Request`. Пакет `http` приходит транзитивно. Функция `base64/alloc` нужна `local-web` для `Engine::encode` и указана явно. [Разбор графа зависимостей](AUDIT-1.8.1.md#3-зависимости-и-функции-cargo).

На Linux `gio` читает `org.gnome.system.proxy`. Для чтения настроек рабочего стола нужны схема GSettings и доступ к пользовательскому бэкенду (обычно dconf). Если схема отсутствует, остаются переменные окружения.

На macOS системный HTTP/HTTPS-прокси обеспечивает фича `system-proxy` у `reqwest` (чтение SCDynamicStore); маршрут `Route::System` получает его автоматически, правок в `src/network/` не требуется. PAC и автообнаружение на macOS не поддерживаются.
