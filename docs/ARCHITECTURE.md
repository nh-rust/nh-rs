# Архитектура

> Документ описывает архитектуру приложения. Реализованное помечено ✅, целевое —
> 🚧 (реализуется на соответствующем этапе, см. `PLAN.md`).

## Текущее состояние

Этап 4 (реальный API): к этапу 3 добавлен `NhentaiClient` (reqwest + rustls)
всеми шестью методами трейта `MangaApi` — проверка ключа (`GET /user/profile`),
каталог (`GET /galleries`), поиск (`GET /search`), детали (`GET /galleries/{id}`),
популярные (`GET /galleries/popular`), random (`GET /galleries/random`).
Модели сверены с записанными живыми ответами сервиса (ленивый десериализатор
пагинации принимает конверт и «голый» массив). Клиентский token bucket
120/60с; серверный 429 с `Retry-After` показывается пользователю. Ридер и
кэш изображений — этап 5.

## Структура модулей

```
src/
  main.rs            ✅ запуск GPUI, корневой вид AppView, переключение экранов
  secrets/
    mod.rs           ✅ трейт SecretStore, KeyringStore, SessionStore, store_for_backend
    error.rs         ✅ SecretsError (thiserror, без технических деталей)
    passphrase_file.rs ✅ ТОЛЬКО Linux: api-key.age (age + парольная фраза)
  api/
    mod.rs           ✅ трейт MangaApi (6 методов), ApiHandle, AuthenticatedClient
    mock.rs          ✅ MockMangaApi: тестовые данные всех методов трейта
    client.rs        ✅ NhentaiClient: reqwest + rustls, token bucket, все 6 эндпоинтов
    models.rs        ✅ Gallery, GalleryListItem, GalleryTitle, Tag, PageInfo,
                     Pagination (ленивый десериализатор), Profile, RandomGallery
    error.rs         ✅ ApiError (thiserror): Network/Unauthorized/RateLimited/BadResponse/Http
                     + user_message() для UI
  images/
    mod.rs           🚧 этап 5: загрузка, декодирование, RenderImage
    cache.rs         🚧 этап 5: moka + дисковый кэш
  settings.rs        ✅ Settings/SecretBackend: toml-конфиг (без секретов), атомарная запись
  ui/
    mod.rs           ✅
    onboarding.rs    ✅ OnboardingView (ввод ключа), StorageChoiceView (выбор бэкенда)
    library.rs       ✅ LibraryView + GalleryDelegate: каталог, поиск, пагинация (этап 3)
    details.rs       ✅ DetailsView: страница тайтла (этап 3)
    reader.rs        🚧 этап 5: ридер
    components.rs    🚧 общие виджеты
```

Правила:

- Весь код сервиса прячется за трейтом `MangaApi`; UI зависит от трейта, а не от reqwest
  (моки, тесты, смена сервиса). Общий handle — `ApiHandle = Arc<dyn MangaApi>`.
- `MockMangaApi` — тестовые данные и разработка UI без сети (`NH_RS_MOCK_API=1`).
- Работа с ключом — только через `secrets::SecretStore`; единственное место `expose_secret()`
  для построения заголовка/записи — `api::AuthenticatedClient` и бэкенды хранилища.

## Экраны и навигация (этапы 2–4) ✅

```mermaid
flowchart TD
  START[Старт] -->|settings.toml: secret_backend| OB[Onboarding: ввод ключа]
  OB -->|ключ валиден + сохранён| LIB[Library: каталог,\nпоиск, пагинация]
  OB -->|хранилище недоступно| CHOICE[Выбор хранилища §6.2]
  CHOICE -->|Повторить| OB
  CHOICE -->|Зашифрованный файл\nтолько Linux| OB2[Onboarding с passphrase_file:\nключ + фраза дважды]
  CHOICE -->|Не сохранять| OB3[Onboarding с session]
  OB2 -->|settings.toml: passphrase_file| OB
  OB3 -->|settings.toml: session| OB
  LIB -->|ListEvent::Confirm\nклик / Enter| DET[Details: страница тайтла]
  DET -->|кнопка «Назад»| LIB
```

Корневой вид `AppView` (main.rs) наблюдает за сущностями экранов через `cx.observe`:

- `OnboardingView` сообщил `StorageUnavailable` → экран выбора хранилища;
- `OnboardingView` сообщил `KeySaved` → экран Library;
- `StorageChoiceView` зафиксировал `choice` → `apply_backend`: запись `secret_backend`
  в `settings.toml`, пересоздание `OnboardingView` с новым бэкендом (API не меняется —
  бэкенд влияет только на хранение ключа);
- `DetailsView` зафиксировал «Назад» → экран Library.

Открытие галереи — через `cx.subscribe` на `ListState`: `ListEvent::Confirm(ix)` →
`GalleryDelegate::gallery_at(ix.row)` (индекс текущей страницы) → Details. С этапа 4
`DetailsView` сам грузит детали по ID (`GET /galleries/{id}`) через `cx.spawn`
в конструкторе; состояния — загрузка / загружено / ошибка с кнопкой «Повторить».

`LibraryView` (этап 4) держит `GalleryDelegate` с серверной пагинацией: только
текущая страница (`items`), счётчик поколений отбрасывает устаревшие ответы,
поиск дебаунсится (300 мс через `background_executor().timer`). `ListState::new`
не запускает поиск автоматически — первая страница каталога грузится вручную
в конструкторе экрана.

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
```

Реализовано (этапы 2–4): UI → трейт `MangaApi` (каталог, поиск, детали,
проверка ключа, популярные, random) → `NhentaiClient` (reqwest) → модели;
хранение ключа — `secrets/`. Выбор реализации — при старте: `NH_RS_MOCK_API=1`
→ `MockMangaApi`, иначе `NhentaiClient` (`build_api` в main.rs). Ридер и
кэш изображений — этап 5.

## Модель потоков

- Блокирующие операции (keyring, age-шифрование, декодирование изображений, дисковый
  кэш) — фоновый executor: `cx.spawn(async move |this, cx| ...)` с блокирующим телом
  (этап 2) либо `cx.background_executor().spawn(...)` (этапы 4–5).
- reqwest-фьючерсы (`ValidateKeyFuture`) уже завёрнуты в `async_compat::Compat` —
  исполняются на исполнителе GPUI.
- Состояние UI меняется только через `cx.spawn` + `entity.update(...)` на главном потоке.
- Параллельные загрузки страниц ограничиваются `Semaphore` (4–6) — этап 5.
- Отмена: при выходе из экрана незавершённые загрузки отменяются (drop задач).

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