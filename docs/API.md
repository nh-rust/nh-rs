# API

> Описываемый интерфейс — API сервиса **nhentai** (v2). Источник правды —
> [nhentai API — Swagger UI](https://nhentai.net/api/v2/docs)
> (OpenAPI 3.1.0).
>
> **Реализовано (этап 2):** трейт `MangaApi` (`src/api/mod.rs`) с методом
> `validate_key` (`GET /user/profile`); реализации — `MockMangaApi` (тестовые
> данные) и `NhentaiClient` (reqwest + rustls, интеграционные тесты на wiremock).
> Каталога, поиска и деталей ещё нет (этап 4); после реализации документ
> синхронизируется с реальным кодом.

## Реализованные части клиента

- `MangaApi::validate_key(&SecretString) -> ValidateKeyFuture` — фьючерс уже
  завёрнут в `async_compat::Compat` и запускается на исполнителе GPUI (раздел 7
  `AGENTS.md`); `Ok(true)` — 200 OK, `Ok(false)` — 401/403, остальное — `ApiError`.
- `ApiError::from_response` классифицирует ответы: 400/422 → `BadResponse`,
  401/403 → `Unauthorized`, 429 → `RateLimited` (с `Retry-After`, если есть),
  5xx/битый JSON → `Http`/`BadResponse`; сетевые ошибки → `Network`.
- Заголовок авторизации строится через `AuthenticatedClient` и помечается
  `HeaderValue::set_sensitive(true)`; ключ не логируется (§6).
- Базовый URL переопределяется переменной окружения `NH_RS_API_BASE_URL`
  (по умолчанию `https://nhentai.net/api/v2/`) — нужно для тестов и dev-сборок.

## Базовые параметры

- Base URL: `https://nhentai.net/api/v2/`
- Авторизация: заголовок `Authorization: Key <ключ>` (API-ключ) или
  `Authorization: User <токен>` (пользовательский токен).
  Для публичного чтения (галереи, поиск, теги) авторизация не требуется.
- Эндпоинт проверки ключа: `GET /user/profile`
  (успех — `200 OK`, неверный ключ — `401 Unauthorized`).

## Эндпоинты

| Назначение       | Метод и путь                                          | Параметры                                                                              | Ответ (модель)                     |
| ---------------- | ----------------------------------------------------- | --------------------------------------------------------------------------------------- | ---------------------------------- |
| Каталог          | `GET /galleries`                                       | `page`, `per_page`, `sort` (`popular`, `date`)                                          | `Pagination<Gallery>`              |
| Поиск            | `GET /galleries/search`                                | `query` (ключевые слова, теги, `language:...`, `-tag`), `page`, `sort`                  | `Pagination<Gallery>` (25/стр.)    |
| Детали тайтла    | `GET /galleries/{id}`                                  | `id`; опционально `include=comments,related`                                            | `Gallery` (с `pages`, `media_id`, `num_pages`) |
| Случайная        | `GET /galleries/random`                                | —                                                                                         | `Gallery`                          |
| Популярные       | `GET /galleries/popular`                               | —                                                                                         | `Pagination<Gallery>`              |
| Похожие          | `GET /galleries/{id}/related`                          | соответствующие параметры                                                                | `Pagination<Gallery>`              |
| Комментарии      | `GET /galleries/{id}/comments`                         | соответствующие параметры                                                                | `Pagination<Comment>`              |
| Профиль (ключ)   | `GET /user/profile`                                    | —                                                                                         | профиль пользователя               |

Особенности:

- В nhentai **нет глав**: объект `Gallery` содержит поле `pages` (список страниц с `t`, `w`, `h`).
- Пагинация: `page` (1-based) + `per_page` (по умолчанию 25, обычно до 100).
  **Важно:** `/galleries/search` игнорирует `per_page` и всегда возвращает 25 элементов на страницу.

## Доставка изображений

- Схема URL страницы: `https://i{1-4}.nhentai.net/galleries/{media_id}/{page_number}.{ext}`;
  хост выбирается из пула `i1`–`i4` (ротация/fallback).
- Заголовок авторизации при скачивании картинок **не нужен** (CDN отдаёт изображения без ключа).
- Форматы: `jpeg` (`j`), `png` (`p`), `gif` (`g`), `webp` — определяется полем `t` в объекте страницы.
- Миниатюры/обложки: хост `t*.nhentai.net`.
- URL статические и не токенизированы — TTL отсутствует.

## Ошибки и лимиты

- Формат ошибок: JSON-объект с полем `error` (строка) и опциональным `details` (массив строк).
- HTTP-статусы: `400/422` — bad request, `401` — неверные/отсутствующие учётные данные,
  `403` — forbidden, `404` — not found, `429` — rate limit, `5xx` — server error.
- Лимиты официально не документированы; клиентские библиотеки используют token bucket
  (например, 120 запросов / 60 секунд). При `429` уважать заголовок `Retry-After` (секунды) и делать backoff.
- Массовый скрейпинг и обход Cloudflare/защиты контента не предусматриваются.