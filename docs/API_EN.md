# API

> English translation of [API.md](API.md). This document is AI-assisted and may contain errors.

The described interface is the **nhentai** service API (v2). The source of truth is the [nhentai API Swagger UI](https://nhentai.net/api/v2/docs) (OpenAPI 3.1.0).

> **Implemented:** the `MangaApi` trait (`src/api/mod.rs`) validates keys and provides catalog, search, tag, gallery-detail and account operations. Implementations are `NhentaiClient` (reqwest + rustls, with wiremock integration tests) and `MockMangaApi` (test data, selected with `NH_RS_MOCK_API=1`).
>
> Model schemas were checked against recorded service responses and the nhentaipy reference client. Where recorded responses differ from section 2 of `AGENTS.md`, the recorded responses take precedence; the difference is recorded in the decision log in §18 of `AGENTS.md`.

## The `MangaApi` trait

All methods return futures wrapped in `async_compat::Compat`, so they can run on the GPUI executor without Tokio (see section 7 of `AGENTS.md`). The UI depends on the trait rather than reqwest; the shared handle type is `ApiHandle = Arc<dyn MangaApi>`.

| Method | Endpoint | Response |
| --- | --- | --- |
| `validate_key(&SecretString)` | `GET /user` | `Ok(true)` on success; `Unauthorized` on 401/403 |
| `list_galleries(page, per_page: Option<u32>)` | `GET /galleries` | `Pagination<GalleryListItem>` |
| `search(query, page, sort: Option<&str>)` | `GET /search` | `Pagination<GalleryListItem>` |
| `tagged_galleries(tag_id, page, per_page, sort: Option<&str>)` | `GET /galleries/tagged` | `Pagination<GalleryListItem>` |
| `search_tags(tag_type, query)` | `POST /tags/search` | `Tag[]`, up to 50 matches |
| `list_tags(tag_type, page, per_page)` | `GET /tags/{type}` | `Pagination<Tag>` |
| `tags_by_ids(ids)` | `GET /tags/ids` | `Tag[]` |
| `gallery(id)` | `GET /galleries/{id}` | `Gallery` |
| `popular()` | `GET /galleries/popular` | `Pagination<GalleryListItem>` |
| `random()` (tests only) | `GET /galleries/random` | `RandomGallery`, containing only `id` |

The implementation is selected when the application starts (`src/main.rs`): `NH_RS_MOCK_API=1` or `true` selects `MockMangaApi`; otherwise `NhentaiClient` is used.

## Account operations

| `MangaApi` method | Endpoint | Response |
| --- | --- | --- |
| `favorites(key, page)` | `GET /favorites?page=N` | `Pagination<GalleryListItem>` |
| `favorite(key, id, set)` | `GET`, `POST` or `DELETE /galleries/{id}/favorite` | `Favorite` |
| `comments(key, id, page)` | `GET /galleries/{id}/comments?page=N&per_page=20` | `Pagination<Comment>` |
| `profile(key, user)` | `GET /user` or `GET /users/{id}/{slug}` | `PublicProfile` |

Requests use the stored API key (`Authorization: Key`). For favorites, `set` chooses the method: `None` reads the state, `Some(true)` adds the gallery, and `Some(false)` removes it.

The client parses the ID, name, slug, avatar, description and favorite tags. `GET /user` hides the email when authenticated with an API key. According to the [OpenAPI document](https://nhentai.net/api/v2/openapi.json), `PUT /user` (including password changes) and `POST /user/avatar` are first-party/internal operations; editing is performed in the official settings.

Publishing a comment with `POST /galleries/{id}/comments` requires a User Token, proof of work and CAPTCHA. The application opens `https://nhentai.net/g/{id}/#comments` in the default browser.

## Basic parameters

- Base URL: `https://nhentai.net/api/v2/`; override it with `NH_RS_API_BASE_URL` for tests and development builds.
- Authorization: `Authorization: Key <key>`. The catalog, search and gallery details do not require authorization. The header is sent for key validation, the account operations described above and filtered subscription searches when a key is available.
- `AuthenticatedClient` builds the authorization header and marks it with `set_sensitive(true)`; the key is never logged (see §6 of `AGENTS.md`).

## Endpoints

| Purpose | Method and path | Parameters | Response |
| --- | --- | --- | --- |
| Catalog | `GET /galleries` | `page` (1-based), `per_page` (up to 100) | `Pagination<GalleryListItem>` |
| Search | `GET /search` | `query`, `page` (1-based), optional `sort` (stage 7b) | `Pagination<GalleryListItem>`, 25/page |
| Galleries by tag | `GET /galleries/tagged` | `tag_id`, `page` (1-based), `per_page` (up to 100), optional `sort` | `Pagination<GalleryListItem>` |
| Card authors | `GET /tags/ids` | Up to 100 unique IDs from `tag_ids`, comma-separated | `Tag[]`; authors use `type=artist` |
| Tag list | `GET /tags/{type}` | `type` ∈ artist, category, character, group, language, parody, tag; `page`, `per_page` (up to 120) | `Pagination<Tag>` |
| Gallery details | `GET /galleries/{id}` | `id` | `Gallery` |
| Popular | `GET /galleries/popular` | — | List-item array |
| Random (tests only) | `GET /galleries/random` | — | `{"id": N}` |
| Key validation | `GET /user` | — | Any successful HTTP status is sufficient |

Recorded API-response details:

- The search path is **`/search`**. It returns 25 items per page and does not send `per_page`.
- The application requests `per_page=25` for the catalog and tag collections; the column count depends on the window width.
- `/galleries/tagged` (stage 7a) takes `tag_id`, `page` and `per_page` (up to 100); `total` in the envelope may be `null`, as in `/search`.
- `POST /tags/search` searches from the beginning of a name across the selected type. Its JSON body is `{"type":"artist","query":"mori","limit":50}` and its response is an unpaginated array. `GET /search` supports `artist:"author name"` and `pages:>=24` (also `>`, `<`, `<=` and `=`).
- `/tags/{type}` (stage 7a) accepts `artist`, `category`, `character`, `group`, `language`, `parody` or `tag`; the default `per_page` is 120. The client uses the default page size and displays every item from `result` in one scrollable table. Both endpoints are public read endpoints and need no authorization header.
- Live `/galleries/popular` responses return a bare array instead of an envelope.
  Trending now keeps the response order and applies language, exclusions, and page count locally. Tags are resolved through `/tags/ids` in batches of up to 100 IDs. When exclusions are active, cards whose tags cannot be verified are hidden. The view sends no sorting or pagination parameters.
- nhentai has **no chapters**: a `Gallery` contains a `pages` field with page objects.

## Filter preset (stage 7b)

User filters are a saved preset in `settings.toml` (`src/settings.rs`, `Filters`): language, excluded tag slugs, page count and sort order.

- **Compilation into `/search`:** language becomes `language:<lang>`, each exclusion becomes `-tag:<slug>`, and the page-count condition becomes, for example, `pages:>=24`. Conditions are separated by spaces and empty fields are omitted.
- **Catalog routing:** while a preset limits the result (`Filters::is_active`), the catalog switches to `/search`; otherwise it uses `GET /galleries`. In `GalleryDelegate::plan()` (`ui/library.rs`), a non-empty user query uses `/search` with the preset appended. An empty query in tag mode with active filters uses `/search` with a tag condition; without active filters it uses `/galleries/tagged`.
- **Sorting:** `Filters::sort` is passed to `/search` and `/galleries/tagged` and does not by itself switch the catalog. Values are free text (for example `popular` or `date` from `AGENTS.md`); the live API does not expose a complete dictionary and the client performs no validation.

The search syntax, based on the nhentaipy reference client, includes keywords, exact phrases in quotes, `-word`, `artist:name`, `language:english`, `tag:"big breasts"`, `pages:>10`, `favorites:>=100` and `uploaded:<7d`.

## Schemas (checked against live responses)

### Pagination envelope `{result, num_pages, per_page, total}`

The `Pagination<T>` deserializer is tolerant: it accepts an envelope object (including `data` as an alias for `result`) and a bare array. With a bare array, `num_pages`, `per_page` and `total` remain `None`. Unknown fields are ignored.

### List item (`GalleryListItem`)

A card without details contains `id`, `media_id` (string), optional `english_title`, optional `japanese_title`, optional `thumbnail` plus dimensions, `num_pages`, `num_favorites`, `tag_ids[]` and `blacklisted`. `display_title()` chooses English title, then Japanese title, then `media_id`.

Author names are resolved with `GET /tags/ids`; for cards with no resolved author or unresolved IDs, `GET /galleries/{id}` is used. A successful empty author list and a request error are handled separately.

### Details (`Gallery`)

`Gallery` contains `id`, `media_id`, a `title` object (`{english?, japanese?, pretty?}`), optional `cover`/`thumbnail` (`{path, width, height}` with relative paths such as `galleries/{media_id}/...`), `scanlator`, optional `upload_date`, `tags[]`, `num_pages`, `num_favorites` and `pages[]`.

`upload_date` is the gallery publication time as Unix seconds. The details page displays it in the system time zone with the offset for the publication date. The model has no date for the original publication of an edition.

- `tags[]`: `{id, type, name, slug, url, count, description?}`. In Rust, `type` is renamed to `tag_type` because `type` is a keyword. Types are `tag`, `artist`, `parody`, `category`, `language`, `group` and `character`.
- `pages[]` (`PageInfo`): `{number, path, width, height, thumbnail?, ...}` — page number, relative file path, dimensions and thumbnail.

### Image delivery (stage 5, implemented)

- Schema paths are relative (`galleries/{media_id}/{number}.jpg`). `images::ImageLoader` adds hosts `https://i{1-4}.nhentai.net`; mirror order is deterministic from an FNV hash of the path. Network errors and 5xx responses try the next mirror; 404 and other 4xx responses fail immediately. `NH_RS_IMAGE_HOSTS` overrides the comma-separated mirror list. Thumbnails and covers use `https://t{1-4}.nhentai.net` by default. Override them with `NH_RS_PREVIEW_HOSTS`; if only `NH_RS_IMAGE_HOSTS` is set, previews use the same mirrors as pages.
- Image downloads do **not** need an authorization header: the CDN serves images without the key, so mirror requests contain no `Authorization` header.
- Supported formats are JPEG (`j`), PNG (`p`), GIF (`g`) and WebP; the `image` crate detects the format from the bytes.
- URLs are static and not tokenized, so they have no TTL. A page-list refresh after a failed download is not needed (see §8 of `AGENTS.md`).
- The memory cache is `MemoryCache` (moka with a byte limit and own accounting, storing decoded images). The disk cache is `DiskCache` in `ProjectDirs::cache_dir()/images`, named by SHA-256 of the URL and written atomically through a temporary file and rename. Parallel loads use `tokio::sync::Semaphore` (4); large pages are downscaled with `fast_image_resize` above 2048 px.

## Errors and limits

- The client reads JSON in chunks up to 4 MiB. Larger bodies produce `BadResponse`. If decoding a successful response fails, `BadResponse` excludes JSON field values. Error bodies exceeding 64 KiB are discarded while preserving status and `Retry-After`. Limits also apply without `Content-Length`.
- Page and cover files are limited to 32 MiB and avatars to 2 MiB. See the [architecture guide](ARCHITECTURE_EN.md) for decoding limits.

- Errors use a JSON object with an `error` string and optional `details` array; the body message is limited to 200 characters.
- `ApiError::from_response` classifies responses: 400/422 become `BadResponse`, 401/403 `Unauthorized`, 429 `RateLimited` with `Retry-After` when provided, and 5xx `Http`. Invalid JSON in a successful response becomes `BadResponse`; network failures become `Network`.
- Connection configuration and proxy authentication have separate errors (`Connection`, `ProxyAuth`). Response details are redacted for requests made with the API key.
- `ApiError::user_message()` returns a UI-safe human-readable message without technical details (see §6 of `AGENTS.md`).
- Client rate limiting uses a 120 requests / 60 seconds token bucket, matching the reference nhentaipy default. An empty bucket returns local `RateLimited` without a network request. For a server 429, the shared client pauses for the full `Retry-After`, or 15 seconds when the header is absent. Requests outside Following automatically retry once when the delay is no more than five seconds; for longer delays, the UI offers a later retry.
- A server 429 pauses requests across the client for the full `Retry-After` interval, or 15 seconds if missing. Following waits at least two seconds between pages and retries the same page up to three times. Without a delay from the server, the retry intervals are 15, 30 and 60 seconds.
- On 30 December 2026, anonymous GET requests to `/galleries/tagged`, `/search`, `/galleries` and `/tags/ids` with two-second pauses returned 200 without rate limit headers. The exact server quota remains unknown. Account settings show how many requests the current client sent in the minute ending with the last server 429, including the rejected request.
- A live check of seven artist subscriptions on 30 December 2026 started with an authenticated `GET /user` (200). The app then used anonymous `GET /search` requests with the saved filters. Ten pages loaded in 19 seconds. The 11th request returned 429 with `Retry-After: 60`. The retry succeeded and all 11 pages matched the saved snapshots. The last author finished after 81 seconds. The client counted 12 requests at the time of the 429, including the profile check. This single observation does not establish a fixed quota.
- With the API key on each of the same 11 search requests, all seven authors loaded in 21 seconds without a 429. All 193 gallery IDs matched. With an account key available, Following now uses it for filtered searches when adding a subscription and refreshing the list. The authenticated quota remains unknown.

## Testing without the live network

Client integration tests (`src/api/client.rs`, wiremock) cover success, 401/403, 429 with and without `Retry-After`, timeouts, connection failures, malformed JSON, 400/422, envelope and bare-array parsing, request parameters, favorites, comments and profiles. Model schemas are additionally checked against recorded responses (`src/api/models.rs`). The [development log](PROGRESS_EN.md) lists the checks performed for each release.
