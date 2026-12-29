# API

[English version](API_EN.md)

> Описываемый интерфейс — API сервиса **nhentai** (v2). Источник правды —
> [nhentai API — Swagger UI](https://nhentai.net/api/v2/docs)
> (OpenAPI 3.1.0).
>
> **Реализовано:** трейт `MangaApi` (`src/api/mod.rs`) для проверки ключа,
> каталога, поиска, тегов, деталей галерей и операций аккаунта. Реализации —
> `NhentaiClient` (reqwest + rustls, интеграционные тесты на wiremock) и
> `MockMangaApi` (тестовые данные, `NH_RS_MOCK_API=1`).
>
> Схемы моделей проверены по записанным ответам сервиса и референсному
> клиенту nhentaipy. Там, где записи живых ответов
> расходятся с разделом 2 `AGENTS.md`, приоритет — за записями; расхождение
> зафиксировано в журнале решений §18 `AGENTS.md`.

## Трейт `MangaApi`

Все методы возвращают фьючерсы в `async_compat::Compat` — их можно запускать
на исполнителе GPUI без tokio (раздел 7 `AGENTS.md`). UI зависит от трейта,
а не от reqwest: общий handle — `ApiHandle = Arc<dyn MangaApi>`.

| Метод                                          | Эндпоинт                 | Ответ                            |
| ---------------------------------------------- | ------------------------ | -------------------------------- |
| `validate_key(&SecretString)`                  | `GET /user`              | `Ok(true)` при успехе, `Unauthorized` при 401/403 |
| `list_galleries(page, per_page: Option<u32>)`  | `GET /galleries`         | `Pagination<GalleryListItem>`    |
| `search(query, page, sort: Option<&str>)`      | `GET /search`            | `Pagination<GalleryListItem>`    |
| `tagged_galleries(tag_id, page, per_page, sort: Option<&str>)` | `GET /galleries/tagged` | `Pagination<GalleryListItem>` |
| `search_tags(tag_type, query)` | `POST /tags/search` | `Tag[]` (до 50 совпадений) |
| `list_tags(tag_type, page, per_page)`          | `GET /tags/{type}`       | `Pagination<Tag>`                |
| `tags_by_ids(ids)`                             | `GET /tags/ids`          | `Tag[]`                           |
| `gallery(id)`                                  | `GET /galleries/{id}`    | `Gallery`                        |
| `popular()`                                    | `GET /galleries/popular` | `Pagination<GalleryListItem>`    |
| `random()` (только тесты)                      | `GET /galleries/random`  | `RandomGallery` (только `id`)    |

Выбор реализации — при старте приложения (`src/main.rs`):
`NH_RS_MOCK_API=1` (или `true`) → `MockMangaApi`, иначе `NhentaiClient`.

## Аккаунтные операции

| Метод `MangaApi` | Эндпоинт | Ответ |
| --- | --- | --- |
| `favorites(key, page)` | `GET /favorites?page=N` | `Pagination<GalleryListItem>` |
| `favorite(key, id, set)` | `GET`, `POST` или `DELETE /galleries/{id}/favorite` | `Favorite` |
| `comments(key, id, page)` | `GET /galleries/{id}/comments?page=N&per_page=20` | `Pagination<Comment>` |
| `profile(key, user)` | `GET /user` или `GET /users/{id}/{slug}` | `PublicProfile` |

Запросы используют сохранённый API-ключ (`Authorization: Key`). Для избранного `set` выбирает метод: `None` — чтение, `Some(true)` — добавление, `Some(false)` — удаление.

Клиент разбирает ID, имя, slug, аватар, описание и любимые теги. `GET /user` скрывает email при авторизации ключом. Согласно [OpenAPI](https://nhentai.net/api/v2/openapi.json), `PUT /user` (включая смену пароля) и `POST /user/avatar` помечены как first-party/internal; редактирование выполняется в официальных настройках.

Публикация `POST /galleries/{id}/comments` требует `User Token`, PoW и CAPTCHA; приложение открывает `https://nhentai.net/g/{id}/#comments` в браузере по умолчанию.

## Базовые параметры

- Base URL: `https://nhentai.net/api/v2/`; переопределяется переменной
  окружения `NH_RS_API_BASE_URL` — нужно для тестов и dev-сборок.
- Авторизация: заголовок `Authorization: Key <ключ>` (API-ключ).
  Для каталога, поиска и деталей галереи авторизация не требуется. Заголовок
  отправляется при проверке ключа и в описанных выше аккаунтных операциях.
- Заголовок авторизации строится через `AuthenticatedClient` и помечается
  `set_sensitive(true)`; ключ не логируется (§6 `AGENTS.md`).

## Эндпоинты

| Назначение     | Метод и путь             | Параметры                                              | Ответ (модель)                     |
| -------------- | ------------------------ | ------------------------------------------------------ | ---------------------------------- |
| Каталог        | `GET /galleries`         | `page` (1-based), `per_page` (до 100)                   | `Pagination<GalleryListItem>`      |
| Поиск          | `GET /search`            | `query`, `page` (1-based), `sort` (опционально, этап 7b) | `Pagination<GalleryListItem>` (25/стр.) |
| Галереи с тегом | `GET /galleries/tagged` | `tag_id`, `page` (1-based), `per_page` (до 100), `sort` (опционально, этап 7b) | `Pagination<GalleryListItem>` |
| Авторы карточек | `GET /tags/ids` | `ids`: до 100 уникальных ID через запятую из `tag_ids` | `Tag[]`; авторы — `type=artist` |
| Список тегов   | `GET /tags/{type}`       | `type` ∈ artist, category, character, group, language, parody, tag; `page`, `per_page` (до 120) | `Pagination<Tag>` |
| Детали тайтла  | `GET /galleries/{id}`    | `id`                                                    | `Gallery`                          |
| Популярные     | `GET /galleries/popular` | —                                                       | массив элементов списка            |
| Случайная (тесты) | `GET /galleries/random`  | —                                                    | `{"id": N}`                        |
| Проверка ключа | `GET /user`      | —                                                       | Достаточно успешного HTTP-статуса   |

Особенности по записанным ответам API:

- Путь поиска — **`/search`**. Эндпоинт отдаёт 25 элементов на страницу,
  `per_page` не отправляется.
- Для каталога и подборок по тегу приложение запрашивает `per_page=25`;
  число колонок зависит от ширины окна.
- `/galleries/tagged` (этап 7a): `tag_id` + `page` + `per_page` (до 100);
  `total` в конверте может быть `null` (ленивая реализация — как у `/search`).
- `POST /tags/search` ищет по началу имени по всему справочнику выбранного типа.
  Тело JSON: `{"type":"artist","query":"mori","limit":50}`. Ответ — массив без пагинации.
  `GET /search` поддерживает `artist:"имя автора"` и `pages:>=24` (также `>`, `<`, `<=`, `=`).
- `/tags/{type}` (этап 7a): `type` ∈ `artist`, `category`, `character`,
  `group`, `language`, `parody`, `tag`; `per_page` по умолчанию — 120.
  Клиент использует размер страницы по умолчанию и показывает все записи
  из `result` в одной прокручиваемой таблице.
  Оба эндпоинта — публичные read-эндпоинты (без заголовка авторизации).
- `/galleries/popular` в живых ответах отдаёт «голый» массив без конверта.
  Раздел «Популярно сейчас» сохраняет порядок и применяет язык, исключения и число страниц на клиенте. Имена тегов загружаются пакетами до 100 ID через `/tags/ids`; отсутствие метаданных при активных исключениях не пропускает непроверенную карточку. Сортировка и пагинация для подборки не запрашиваются.
- В nhentai **нет глав**: объект `Gallery` содержит поле `pages`
  (список объектов страниц — см. ниже).

## Фильтры-пресет (этап 7b)

Пользовательские фильтры — сохраняемый пресет в `settings.toml`
(`src/settings.rs`, `Filters`): язык, исключённые теги (слаги), объём и сортировка.

- **Компиляция в строку `/search`** (`Filters::compile`): язык →
  `language:<lang>`, каждое исключение → `-tag:<slug>`, объём → `pages:>=24`
  (пример). Условия соединяются через пробел. Пустые поля пропускаются.
- **Каталог переключается на `/search`**, пока пресет ограничивает выборку
  (`Filters::is_active`); иначе — `GET /galleries`.
  Маршрутизация — `GalleryDelegate::plan()` (`ui/library.rs`):
  непустой пользовательский запрос → `/search` (пресет добавляется к нему);
  режим «по тегу» с пустым запросом и активными фильтрами → `/search`
  с условием по тегу; без активных фильтров → `/galleries/tagged`.
- **Сортировка** (`Filters::sort`) передаётся параметром `sort` эндпоинтам
  `/search` и `/galleries/tagged` и не активизирует переключение каталога
  сама по себе. Значения — свободный текст (примеры из `AGENTS.md`:
  `popular`, `date`); живой API не позволяет проверить полный словарь
  значений, клиент ничего не валидирует.

Синтаксис строки поиска (по референсному клиенту nhentaipy): ключевые слова,
`"точная фраза"`, `-слово`, `artist:name`, `language:english`,
`tag:"big breasts"`, `pages:>10`, `favorites:>=100`, `uploaded:<7d`.

## Схемы (проверены по живым ответам)

### Пагинация: конверт `{result, num_pages, per_page, total}`

Десериализатор `Pagination<T>` лоялен: принимает и конверт-объект
(в том числе с алиасом `data` для `result`), и «голый» массив — тогда
`num_pages`/`per_page`/`total` остаются `None`. Неизвестные поля пропускаются.

### Элемент списка (`GalleryListItem`)

Карточка без деталей: `id`, `media_id` (строка), `english_title?`,
`japanese_title?`, `thumbnail?` + размеры, `num_pages`, `num_favorites`,
`tag_ids[]`, `blacklisted`. Отображаемое название — `display_title()`:
english → japanese → `media_id`.

Имена авторов разрешаются через `GET /tags/ids`; для карточек без найденного
автора или с неразрешёнными ID используется `GET /galleries/{id}`. Успешный
пустой список авторов и ошибка запроса обрабатываются отдельно.

### Детали (`Gallery`)

`id`, `media_id`, объект `title` (`{english?, japanese?, pretty?}`),
`cover?` / `thumbnail?` — `{path, width, height}` (относительные пути вида
`galleries/{media_id}/...`), `scanlator`, `upload_date?`, `tags[]`,
`num_pages`, `num_favorites`, `pages[]`.

`upload_date` — время публикации галереи на сервисе в секундах Unix. На странице
работы оно отображается в системном часовом поясе с учётом смещения на дату
публикации. Даты исходного выпуска издания в модели нет.

- `tags[]`: `{id, type, name, slug, url, count, description?}` — поле `type`
  в Rust переименовано в `tag_type` (ключевое слово); типы: `tag`, `artist`,
  `parody`, `category`, `language`, `group`, `character`.
- `pages[]` (`PageInfo`): `{number, path, width, height, thumbnail?, ...}` —
  номер, относительный путь файла, размеры и миниатюра.

### Доставка изображений (этап 5, реализовано)

- Пути в схемах — относительные (`galleries/{media_id}/{number}.jpg`);
  `images::ImageLoader` подставляет хосты `https://i{1-4}.nhentai.net`
  (`images/mod.rs`): порядок зеркал детерминирован FNV-хешем пути, при сетевой
  ошибке и 5xx пробуется следующее зеркало (404 и прочие 4xx — ошибка сразу).
  Список зеркал переопределяется `NH_RS_IMAGE_HOSTS` (через запятую).
  У миниатюр и обложек отдельный пул `https://t{1-4}.nhentai.net`:
  `NH_RS_PREVIEW_HOSTS` задаёт его явно, а при указании только
  `NH_RS_IMAGE_HOSTS` используется тот же список, что и для страниц.
- Заголовок авторизации при скачивании картинок **не нужен** (CDN отдаёт
  изображения без ключа) — запросы к зеркалам идут без `Authorization`.
- Форматы: `jpeg` (`j`), `png` (`p`), `gif` (`g`), `webp` — декодирует крейт
  `image` по содержимому байт.
- URL статические и не токенизированы — TTL отсутствует; перезапрос списка
  страниц при ошибке загрузки не нужен (§8 `AGENTS.md`).
- Кэш (§8): память — `MemoryCache` (moka + лимит по байтам, own accounting;
  хранит декодированные изображения), диск — `DiskCache` в
  `ProjectDirs::cache_dir()/images` (имя файла — SHA-256 от URL, запись
  атомарная: temp + rename). Параллельные загрузки — `tokio::sync::Semaphore`
  (4); даунскейл больших страниц — `fast_image_resize` (порог 2048 px).

## Ошибки и лимиты

- Клиент читает JSON порциями до 4 МиБ. Превышение даёт `BadResponse`. При ошибке разбора успешного ответа в `BadResponse` не попадают значения полей JSON. Текст HTTP-ошибки ограничен 64 КиБ: при превышении тело отбрасывается, статус и `Retry-After` сохраняются. Ограничения проверяются и без `Content-Length`.
- Размер файла страницы или обложки ограничен 32 МиБ, аватара — 2 МиБ. Проверки при декодировании описаны в [архитектуре](ARCHITECTURE.md).

- Формат ошибок: JSON-объект с полем `error` (строка) и опциональным
  `details` (массив строк); из тела извлекается сообщение (до 200 символов).
- `ApiError::from_response` классифицирует ответы: 400/422 → `BadResponse`,
  401/403 → `Unauthorized`, 429 → `RateLimited` (с `Retry-After`, если есть,
  потолок 60 с), 5xx → `Http`; битый JSON успешного ответа → `BadResponse`;
  сетевые ошибки → `Network`.
- Ошибки настройки подключения и аутентификации прокси выделяются отдельно
  (`Connection`, `ProxyAuth`). Текст ответа для запросов с API-ключом скрывается.
- `ApiError::user_message()` — человекочитаемое сообщение для UI без
  технических деталей (§6 `AGENTS.md`).
- Клиентский rate limiting: token bucket 120 запросов / 60 секунд
  (дефолт референсного клиента nhentaipy). Пустой бакет — локальный
  `RateLimited` **без** сетевого запроса. Для серверного `429` клиент один раз
  выжидает `Retry-After` и повторяет запрос, если задержка не превышает 5 секунд;
  при большей задержке отдаёт ошибку пользователю с кнопкой «Повторить». Если
  `Retry-After` отсутствует, повтор не выполняется.
- Серверные лимиты официально не задокументированы. Клиентский лимит не
  гарантирует отсутствие ответов `429`.
- Массовый скрейпинг и обход Cloudflare/защиты контента не предусматриваются.

## Проверка без живой сети

Интеграционные тесты клиента (`src/api/client.rs`, wiremock) покрывают:
успех, 401/403, 429 с/без `Retry-After`, таймаут, отказ соединения,
битый JSON, 400/422, разбор конверта и «голого» массива, параметры запроса,
избранное, комментарии и профили. Схемы моделей дополнительно сверены с
записанными ответами (`src/api/models.rs`). Фактические проверки по версиям
перечислены в [журнале разработки](PROGRESS.md).
