# Архитектура

> Документ описывает архитектуру приложения. Реализованное помечено ✅, целевое —
> 🚧 (реализуется на соответствующем этапе, см. `PLAN.md`).

## Текущее состояние

Этап 9b (отслеживание авторов и групп): отметки «Следить» / «Не следить»
на вкладках «Авторы» и «Группы» экрана тегов; хранятся локально
(`src/store.rs`: `data_dir/followed.json`, атомарная запись, дедупликация
по `tag_id`). Экран «Подписки» (`ui/followed.rs`, кнопка в шапке Library):
список отслеживаемых тегов с типом и датой, клик открывает Library в
режиме «по тегу» (`GET /galleries/tagged`), «Не следить» снимает отметку.
Push-уведомлений о новых работах в API nhentai v2 нет — проверка новых
галерей выполняется вручную (подпись на экране).

Этап 9a (выгрузка CBZ): галереи экспортируются в ZIP-архив страниц
(Comic Book ZIP) в каталог загрузок пользователя
(`directories::UserDirs::download_dir` — XDG_DOWNLOAD_DIR на Linux,
FOLDERID_Downloads на Windows). Модуль `src/export.rs`: `sanitize_stem`
(безопасное имя файла), `entry_name` (`{number:03}.{ext}`), `CbzBuilder`
(инкрементальный ZIP-писатель, `CompressionMethod::Stored` — страницы уже
сжатые изображения; временный файл + rename, Drop-очистка прерванного
экспорта). Байты страниц — `ImageLoader::load_raw` (исходное качество, без
декодирования: диск → сеть, семафор, ротация зеркал). Кнопки: Details —
«Сохранить CBZ» (одна галерея), Library — «Экспорт страницы» (пакетно все
галереи текущей страницы списка); прогресс на кнопках, ошибки отдельных
страниц пропускаются и суммируются. Торрент не реализуется: в API nhentai
v2 нет торрент-эндпоинта.

Этап 8b (режимы чтения и оффлайн-кэш): ридер умеет два режима — вертикальная
прокрутка (`ReaderMode::Continuous`, виртуализированный `gpui::list`) и
постраничный (`ReaderMode::Page`: одна страница, кнопки «‹ Назад» /
«Далее ›», предзагрузка текущей ±1); режим и RTL (`reader_rtl`) — поля
`settings.toml`, переключатели в шапке ридера применяют их сразу и сохраняют
(`Settings::save_reader_settings`). RTL разворачивает порядок кнопок
постраничного режима. Страница тайтла — кнопка «Скачать для оффлайн»:
preload всех страниц через `ImageLoader` (по задаче на страницу, тяжёлая
часть в `background_executor` через `Compat`, параллелизм ограничивает
семафор загрузчика — 4), прогресс на кнопке, ошибки страниц пропускаются.

Этап 8a (закладки и история чтения): локальное хранилище `src/store.rs`
(`data_dir/bookmarks.json`, `data_dir/history.json` — атомарная запись,
битый файл → пустой список с warn) и экран «Избранное / История»
(`ui/saved.rs`, кнопки в шапке Library). Страница тайтла — переключатель
избранного («☆/★ В избранном») и «Продолжить со стр. N» (ридер открывается
с последней посещённой страницы — якорь прокрутки списка); при выходе из
ридера страница фиксируется в истории (лимит 100 записей).

Этап 7b (фильтры-пресет): сохраняемый пресет фильтров в `settings.toml`
(язык, исключённые теги, сортировка) применяется «на все действия» —
компилируется в строку `/search` (`language:<lang> -tag:<slug>…`), при
активных фильтрах каталог переключается с `GET /galleries` на `/search`,
сортировка передаётся `/search` и `/galleries/tagged`; редактирование —
раздел в экрана настроек. Этап 7a (списки тегов и навигация): экран тегов
(`ui/tags.rs`: вкладки типов — теги, авторы, группы, паралели, персонажи,
категории, языки; `GET /tags/{type}` с серверной пагинацией и клиентским
фильтром по подстроке). Клик по тегу открывает Library в режиме «по тегу»
(`GET /galleries/tagged`); теги на странице деталей кликабельны. Этап 6
(настройки и полировка ядра): ядро MVP завершено. Добавлены экран
настроек (`ui/settings.rs`: тема, фильтры, смена ключа, выход) и модуль
палитры (`ui/theme.rs`: тёмная/светлая тема §9 в GPUI-глобали, смена без
пересоздания экранов). Жизненный цикл ключа (§6): стартовое чтение keyring
в `background_executor` (Boot → Library/Onboarding/StorageChoice) и ленивая
валидация — 401/403 с контент-экрана удаляет ключ и возвращает на
Onboarding. Клиент — автоповтор одного запроса при 429 с `Retry-After`
(≤ 5 с). Постраничный режим, RTL и оффлайн-скачивание — этап 8b.

## Структура модулей

```
src/
  main.rs            ✅ запуск GPUI, корневой вид AppView, переключение экранов
  secrets/
    mod.rs           ✅ трейт SecretStore, KeyringStore, SessionStore, store_for_backend
    error.rs         ✅ SecretsError (thiserror, без технических деталей)
    passphrase_file.rs ✅ ТОЛЬКО Linux: api-key.age (age + парольная фраза)
  api/
    mod.rs           ✅ трейт MangaApi (8 методов), ApiHandle, AuthenticatedClient
    mock.rs          ✅ MockMangaApi: тестовые данные всех методов трейта
    client.rs        ✅ NhentaiClient: reqwest + rustls, token bucket, все эндпоинты
    models.rs        ✅ Gallery, GalleryListItem, GalleryTitle, Tag, TagType, PageInfo,
                     Pagination (ленивый десериализатор), Profile, RandomGallery
    error.rs         ✅ ApiError (thiserror): Network/Unauthorized/RateLimited/BadResponse/Http
                     + user_message() для UI
  images/
    mod.rs           ✅ ImageLoader: память → диск → сеть, ротация зеркал
                     i1–i4 (FNV-хеш пути), Semaphore(4), декодирование image,
                     даунскейл fast_image_resize (порог 2048 px), RGBA→BGRA →
                     RenderImage; load_raw — исходные байты без декодирования
                     (CBZ-экспорт, этап 9a); ImageLoaderHandle = Arc<ImageLoader>;
                     NH_RS_IMAGE_HOSTS — переопределение зеркал
    cache.rs         ✅ MemoryCache (moka + байтовый лимит own accounting) и
                     DiskCache (cache_dir, SHA-256 от URL, temp + rename)
  settings.rs        ✅ Settings/SecretBackend/ThemeSetting/Filters/ReaderMode:
                      toml-конфиг
                     (без секретов), атомарная запись; Filters (этап 7b):
                     язык/исключения/сортировка, compile() → строка /search;
                     reader_mode/reader_rtl — режимы чтения (этап 8b)
  store.rs           ✅ локальное хранилище закладок, истории чтения и
                     отслеживаемых тегов (этапы 8a, 9b): bookmarks.json /
                     history.json / followed.json в data_dir, атомарная
                     запись, битый файл → пустой список; лимит истории 100;
                     форматирование дат без зависимостей
  export.rs          ✅ выгрузка галерей в CBZ (этап 9a): sanitize_stem
                      (безопасное имя файла), entry_name, CbzBuilder
                      (ZIP Stored, temp + rename, Drop-очистка)
  ui/
    mod.rs           ✅
    onboarding.rs    ✅ OnboardingView (ввод ключа, уведомления), StorageChoiceView
                     (выбор бэкенда)
    library.rs       ✅ LibraryView + GalleryDelegate: каталог, поиск, пагинация
                     (этап 3); кнопка «Настройки», флаг «ключ отклонён» (этап 6);
                     режим «по тегу» + кнопка «Теги» (этап 7a); пресет фильтров:
                     plan() — маршрутизация каталог/тег/поиск, refresh_filters
                     (этап 7b); кнопки «Избранное»/«История» (этап 8a);
                     пакетный «Экспорт страницы» в CBZ (этап 9a); кнопка
                     «Подписки» (этап 9b)
    details.rs       ✅ DetailsView: страница тайтла (этап 3); «Читать» → Reader
                     (этап 5); флаг «ключ отклонён» (этап 6); кликабельные теги
                     (этап 7a); закладка («☆/★ В избранном») и «Продолжить
                     со стр. N» (этап 8a); «Скачать для оффлайн» — preload
                     страниц через ImageLoader (этап 8b); «Сохранить CBZ» —
                     экспорт галереи в архив (этап 9a)
    reader.rs        ✅ ReaderView: виртуализированный список (gpui::list +
                     ListState), плейсхолдеры по PageInfo, предзагрузка 3
                     страниц, «Назад»/«Повторить» (этап 5); открытие с
                     заданной страницы и снимок для истории чтения (этап 8a);
                     постраничный режим, переключатели режима и RTL в шапке
                     (этап 8b)
    saved.rs         ✅ SavedView: «Избранное»/«История» — список из локального
                     хранилища, клик → Details, удаление закладки (этап 8a)
    followed.rs      ✅ FollowedView: «Подписки» — отслеживаемые авторы и
                     группы из локального хранилища, клик → Library «по
                     тегу», «Не следить» снимает отметку (этап 9b)
    settings.rs      ✅ SettingsView: тема, фильтры-пресет (этап 7b), смена
                     ключа, выход (этап 6)
    tags.rs          ✅ TagsView: списки тегов GET /tags/{type} — вкладки типов,
                     фильтр по подстроке, пагинация (этап 7a); «Следить»/
                     «Не следить» на вкладках «Авторы»/«Группы» (этап 9b)
    theme.rs         ✅ Palette (§9): тёмная/светлая тема в GPUI-глобали
                     (set_palette/current_palette), экраны читают в render
    components.rs    🚧 общие виджеты
```

Правила:

- Весь код сервиса прячется за трейтом `MangaApi`; UI зависит от трейта, а не от reqwest
  (моки, тесты, смена сервиса). Общий handle — `ApiHandle = Arc<dyn MangaApi>`.
- `MockMangaApi` — тестовые данные и разработка UI без сети (`NH_RS_MOCK_API=1`).
- Работа с ключом — только через `secrets::SecretStore`; единственное место `expose_secret()`
  для построения заголовка/записи — `api::AuthenticatedClient` и бэкенды хранилища.

## Экраны и навигация (этапы 2–9b) ✅

```mermaid
flowchart TD
  START[Старт] -->|secret_backend = keyring| BOOT[Boot: чтение keyring\nв background_executor]
  START -->|session / passphrase_file| OB[Onboarding: ввод ключа]
  BOOT -->|ключ найден| LIB[Library: каталог,\nпоиск, пагинация]
  BOOT -->|записи нет| OB
  BOOT -->|хранилище недоступно| CHOICE[Выбор хранилища §6.2]
  OB -->|ключ валиден + сохранён| LIB
  OB -->|хранилище недоступно| CHOICE
  CHOICE -->|Повторить\nkeyring| BOOT
  CHOICE -->|Зашифрованный файл\nтолько Linux| OB2[Onboarding с passphrase_file:\nключ + фраза дважды]
  CHOICE -->|Не сохранять| OB3[Onboarding с session]
  OB2 -->|settings.toml: passphrase_file| OB
  OB3 -->|settings.toml: session| OB
  LIB -->|ListEvent::Confirm\nклик / Enter| DET[Details: страница тайтла]
  DET -->|«Читать»\nесли есть страницы| READER[Reader: прокрутка страниц]
  READER -->|«Назад»| DET
  DET -->|кнопка «Назад»| LIB
  LIB -->|кнопка «Настройки»| SET[Settings: тема, фильтры,\nсмена ключа, выход]
  SET -->|«Назад»| LIB
  SET -->|фильтры сохранены: refresh_filters| LIB
  SET -->|Сменить ключ / Выйти| OB
  LIB -->|кнопка «Теги»| TAGS[Tags: теги, авторы,\nгруппы, языки]
  TAGS -->|клик по тегу| TAGLIB[Library: галереи с тегом\nGET /galleries/tagged]
  TAGLIB -->|«Назад»| LIB
  DET -->|клик по тегу| TAGLIB
  TAGS -->|«Назад»| LIB
  LIB -->|кнопки «Избранное»/«История»\nэтап 8a| SAVED[Saved: избранное,\nистория чтения]
  SAVED -->|клик по строке| DET
  SAVED -->|«Назад»| LIB
  DET -->|«Продолжить со стр. N»\nэтап 8a| READER
  LIB -->|кнопка «Подписки»\nэтап 9b| FOLLOWED[Followed: отслеживаемые\nавторы и группы]
  FOLLOWED -->|клик по тегу\nэтап 9b| TAGLIB
  FOLLOWED -->|«Назад»| LIB
  TAGS -->|«Следить»\nэтап 9b| FOLLOWSTORE[(data_dir/followed.json)]
  FOLLOWED -.-> FOLLOWSTORE
  LIB -.->|401/403\nленивая валидация| OB
  DET -.->|401/403\nленивая валидация| OB
  TAGS -.->|401/403\nленивая валидация| OB
```

Корневой вид `AppView` (main.rs) наблюдает за сущностями экранов через `cx.observe`:

- стартовый Boot: keyring-бэкенд → `secrets::read_keyring_key()` в
  `background_executor` (§6 шаг 2): ключ найден → Library (валидация ленивая),
  `NoEntry` → Onboarding, ошибка хранилища → StorageChoice;
- `OnboardingView` сообщил `StorageUnavailable` → экран выбора хранилища;
- `OnboardingView` сообщил `KeySaved` → экран Library;
- `StorageChoiceView` зафиксировал `choice` → `apply_backend`: запись `secret_backend`
  в `settings.toml`, пересоздание `OnboardingView` с новым бэкендом (API не меняется —
  бэкенд влияет только на хранение ключа); `choice = keyring` («Повторить», §6.2) —
  повторный опрос хранилища через Boot;
- `DetailsView` зафиксировал «Назад» → экран Library;
- `DetailsView` зафиксировал «Читать» (флаг `read`, галерея загружена и есть
  страницы) → `open_reader`: экран Reader (этап 5);
- `ReaderView` зафиксировал «Назад» → экран Details; посещённая страница
  фиксируется в истории чтения (`store::record_reading` в фоне, этап 8a);
  сущность Reader освобождается — незавершённые загрузки становятся no-op;
- `LibraryView` зафиксировал запрос настроек → экран Settings (этап 6);
- `LibraryView` зафиксировал запрос экрана «Теги» → экран Tags (этап 7a);
- `LibraryView` зафиксировал запрос «Избранное»/«История» → экран Saved
  (этап 8a);
- `LibraryView` зафиксировал запрос «Подписки» → экран Followed (этап 9b);
- `FollowedView` зафиксировал выбор тега → `open_tagged_library` (клик по
  строке списка отслеживаемых тегов); «Назад» → Library (или Onboarding,
  если Library нет);
- `SavedView` зафиксировал выбор галереи → экран Details (клик по строке
  списка); «Назад» → Library (или Onboarding, если Library нет);
- `TagsView` зафиксировал выбор тега → `open_tagged_library`: Library
  пересоздаётся в режиме «по тегу» (`LibraryView::tagged`, флаг
  `pending_tag` сбрасывается при создании); «Назад» → Library (если есть)
  или Onboarding;
- `DetailsView` зафиксировал клик по тегу → `open_tagged_library` (этап 7a);
- `SettingsView` зафиксировал выбор темы → `apply_theme` (запись в `settings.toml` +
  палитра в глобаль + `gpui_component::Theme::change`, экраны не пересоздаются);
  «Сменить ключ»/«Выйти» → пересоздание Onboarding (при выходе ключ удаляется
  через `secrets::delete_stored_key` в фоне).

Ленивая валидация ключа (§6, этап 6): контент-эндпоинты (каталог/поиск/детали/
теги) при 401/403 поднимают флаг `key_rejected` (`GalleryDelegate`,
`DetailsView`, `TagsView`); `AppView` наблюдает за флагами, удаляет ключ
согласно бэкенду (в фоне) и возвращает пользователя на Onboarding с
уведомлением. В мок-режиме поведение инжектируется через
`MockMangaApi::set_unauthorized`.

Тема (§9, этап 6): `ui/theme.rs` хранит палитры dark/light в GPUI-глобали;
экраны читают палитру в `render` (`current_palette(cx)`), поэтому смена темы —
это запись в `settings.toml`, обновление глобали и `Theme::change` (перерисовывает
все окна). Тема из настроек применяется в `main` до открытия окна.

Открытие галереи — через `cx.subscribe` на `ListState`: `ListEvent::Confirm(ix)` →
`GalleryDelegate::gallery_at(ix.row)` (индекс текущей страницы) → Details. С этапа 4
`DetailsView` сам грузит детали по ID (`GET /galleries/{id}`) через `cx.spawn`
в конструкторе; состояния — загрузка / загружено / ошибка с кнопкой «Повторить».

`LibraryView` (этап 4) держит `GalleryDelegate` с серверной пагинацией: только
текущая страница (`items`), счётчик поколений отбрасывает устаревшие ответы,
поиск дебаунсится (300 мс через `background_executor().timer`). `ListState::new`
не запускает поиск автоматически — первая страница каталога грузится вручную
в конструкторе экрана. С этапа 7a делегат умеет режим «по тегу» (`tag:
Option<Tag>`): пустой запрос → `GET /galleries/tagged`, непустой → `GET
/search` (поиск перекрывает тег), очистка поиска → возвращает список по тегу;
заголовок экрана — «Каталог» / «Поиск» / «Тег: {name}».

`TagsView` (этап 7a): вкладки типов (`TagType::ALL` — 7 типов), список
«имя · счётчик» с серверной пагинацией («‹» / «›») и клиентским фильтром по
подстроке (поле `InputState`, создаётся лениво в `render`; фильтр применяется
к загруженной странице, между вкладками сохраняется). Счётчик поколений
отбрасывает устаревшие ответы (паттерн `GalleryDelegate`). Выбор тега —
take-флаг `tag_selected` (AppView: `open_tagged_library`).

`SavedView` (этап 8a): «Избранное» и «История» — два режима одного экрана
(вкладки в шапке). Данные читаются из локального хранилища `store.rs` при
создании экрана и при переключении режима (синхронно: файлы маленькие).
Клик по строке — take-флаг `open` (AppView: `open_gallery` по ID); у
закладок есть «Удалить». Секреты в хранилище не хранятся (id, название,
числа); запись атомарная (temp + rename, как `settings.toml`).

История чтения пишется при выходе из ридера: `AppView` забирает снимок
(`ReaderView::history_entry`) и вызывает `store::record_reading` в
`background_executor` (§7: файловый ввод-вывод — фон). «Продолжить со
стр. N» (Details) → `open_reader(gallery, Some(page))` → `ListState::
scroll_to(ListOffset)` — якорь прокрутки резолвится при первом layout
списка, страницы выше якоря не рендерятся.

`ReaderView` (этап 5): список — нативный `gpui::list` + `ListState`
(виртуализация из коробки); высота каждой страницы известна заранее из
`PageInfo.width/height` — плейсхолдер резервирует место, скролл не прыгает.
Предзагрузка следующих 3 страниц запускается из обработчика прокрутки
(`set_scroll_handler`, `visible_range`) и из отрисовки видимых элементов;
дедупликация — множество `loading`. Один `ImageLoaderHandle` на всё приложение
(`Arc<ImageLoader>` в `AppView`): кэш страниц переживает переходы между
галереями. Блокирующие части (декодирование, дисковый кэш) —
`background_executor().spawn`, результат применяется через `update` на главном
потоке; отмена при выходе — слабая ссылка на сущность не апгрейдится.

Режимы чтения (этап 8b): `ReaderMode` (`settings.toml`, `reader_mode`) —
`Continuous` (виртуализированный список, как выше) и `Page` (одна страница +
панель «‹ Назад» / «Далее ›»; предзагрузка текущей ±1 через тот же
`spawn_load`-пайплайн; границы клампятся). Переключатели режима и RTL в
шапке применяют настройки сразу и пишут их через
`Settings::save_reader_settings` (точечная запись двух полей); RTL
разворачивает порядок кнопок только в постраничном режиме. При возврате к
прокрутке список якорится на текущую страницу (`ListState::scroll_to`).

Оффлайн-скачивание (этап 8b, Details): «Скачать для оффлайн» запускает по
задаче на страницу через `ImageLoader::load` (память → диск → сеть;
параллелизм ограничивает семафор загрузчика — 4; тяжёлая часть в
`background_executor` через `Compat`, результат — `update` на главном
потоке). Прогресс («Скачано N/M…») и итог («Оффлайн: N стр.») — состояние
кнопки; ошибки отдельных страниц пропускаются и суммируются в счётчике.
Повторное нажатие добивает недостающие страницы (уже скачанные берутся из
кэша без сети).

Поля ввода (`InputState`) создаются лениво в `render` (нужен `&mut Window`), поэтому
экраны можно пересоздавать без окна; «Забыл пароль» обнуляет сущности полей.
`LibraryView` тоже создаётся лениво в `render` (его `ListState` требует окно).

## Потоки данных

```mermaid
flowchart LR
  UI[UI экраны GPUI] -->|треит MangaApi| API[api::client reqwest]
  API -->|JSON| Models[models]
  UI -->|URL страниц| IMG[images]
  IMG -->|декодирование| Cache[images::cache]
  Cache -->|moka память| Mem[(in-memory кэш)]
  Cache -->|cache_dir| Disk[(дисковый кэш)]
  Secrets[secrets::SecretStore] -->|SecretString| API
  UI -->|закладки, история чтения| Store[store.rs]
  Store -->|data_dir JSON| Files[(bookmarks.json,\nhistory.json)]
```

Реализовано (этапы 2–8b): UI → трейт `MangaApi` (каталог, поиск, детали,
проверка ключа, популярные, random) → `NhentaiClient` (reqwest) → модели;
хранение ключа — `secrets/`. Ридер → `ImageLoader::load` (память → диск →
сеть с ротацией зеркал) → декодирование → `RenderImage` в UI. Избранное и
история чтения — локальное хранилище `store.rs` (этап 8a, без API). Выбор
реализации — при старте: `NH_RS_MOCK_API=1` → `MockMangaApi`, иначе
`NhentaiClient` (`build_api` в main.rs); зеркала изображений —
`NH_RS_IMAGE_HOSTS`.

## Модель потоков

- Блокирующие операции (keyring, age-шифрование, декодирование изображений, дисковый
  кэш) — фоновый executor: `cx.spawn(async move |this, cx| ...)` с блокирующим телом
  (этап 2) либо `cx.background_executor().spawn(...)` (этапы 4–5).
- reqwest-фьючерсы (`ValidateKeyFuture`) уже завёрнуты в `async_compat::Compat` —
  исполняются на исполнителе GPUI.
- Состояние UI меняется только через `cx.spawn` + `entity.update(...)` на главном потоке.
- Параллельные загрузки страниц ограничиваются `tokio::sync::Semaphore` (4) —
  семафор внутри `ImageLoader`, разрешение выдаётся на загрузку из сети (§7).
- Отмена: при выходе из экрана незавершённые загрузки становятся no-op —
  слабая ссылка на сущность ридера не апгрейдится после drop (§7: «drop задач»).

Паттерн GPUI 0.3 (важно): `cx.spawn(async move |this, cx| { ... })` — асинхронное
замыкание, а не замыкание, возвращающее async-блок; `&mut Window` в захватах не
используется (требует `'static`).

## Различия платформ

| Что                | Linux                              | Windows                          |
| ------------------ | ---------------------------------- | -------------------------------- |
| Хранилище ключа    | Secret Service (keyring)           | Credential Manager               |
| Запасное хранилище | `passphrase_file` (age, раздел 6.2 `AGENTS.md`) | нет (только «Повторить» / «Не сохранять») |
| Платформа UI       | Wayland / X11                      | Win32                            |

Весь код `passphrase_file` — под `#[cfg(target_os = "linux")]`; на Windows модуль не
компилируется. Match'и по `SecretBackend` исчерпывающи на обеих ОС
(`#[cfg(not(target_os = "linux"))]`-ветки; вне Linux `passphrase_file`
заменяется на `session` — `effective_backend` в main.rs).

macOS не поддерживается: код под `cfg(target_os = "macos")` не добавляется.