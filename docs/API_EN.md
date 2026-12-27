# API

> English translation of [API.md](API.md). This document is AI-assisted and may contain errors.

nh-rs uses the nhentai v2 API. The source of truth is the [OpenAPI documentation](https://nhentai.net/api/v2/docs).

## `MangaApi`

The UI depends on the `MangaApi` trait and receives an `ApiHandle = Arc<dyn MangaApi>`. The real implementation is `NhentaiClient`; `MockMangaApi` is selected with `NH_RS_MOCK_API=1`.

| Operation | Endpoint | Result |
| --- | --- | --- |
| Validate key | `GET /user` | `true` on success; 401/403 is unauthorized |
| Gallery catalog | `GET /galleries` | `Pagination<GalleryListItem>` |
| Search | `GET /search` | `Pagination<GalleryListItem>`, always 25 per page |
| Tag galleries | `GET /galleries/tagged` | `Pagination<GalleryListItem>` |
| Tag search | `POST /tags/search` | Up to 50 `Tag` values |
| Tag list | `GET /tags/{type}` | `Pagination<Tag>` |
| Tags by ID | `GET /tags/ids` | `Tag[]` |
| Gallery details | `GET /galleries/{id}` | `Gallery` |
| Popular galleries | `GET /galleries/popular` | Gallery list |
| Random gallery | `GET /galleries/random` | Gallery ID |

## Account operations

Account favorites, comments and profiles use the API key with `Authorization: Key <key>`.

- Favorites: `GET /favorites` and `/galleries/{id}/favorite`.
- Comments: `GET /galleries/{id}/comments`.
- Profiles: `GET /user` and `GET /users/{id}/{slug}`.

Publishing comments requires a User Token, proof of work and CAPTCHA. nh-rs opens the official gallery page at `#comments` in the default browser.

## Requests and limits

- Base URL: `https://nhentai.net/api/v2/`; override it with `NH_RS_API_BASE_URL`.
- Public catalog, search, tags and gallery details do not require authorization.
- The client uses a 120 requests / 60 seconds token bucket.
- HTTP 429 honors `Retry-After` and retries once when the delay is at most five seconds.
- Search uses `/search` and ignores `per_page`; it always returns 25 results per page.
- Gallery and tag lists request up to 25 items for the UI. Tag lists can return up to 120 items from the service.

## Models and images

nh-rs accepts both pagination envelopes (`result`, `num_pages`, `per_page`, `total`) and bare arrays. Unknown fields are ignored. nhentai has no chapter model: a `Gallery` contains its `pages` array.

Image URLs are built from relative page paths and the `i1`–`i4` CDN pool. Images do not receive the API key. The image loader rotates mirrors on server failures, decodes JPEG, PNG, GIF and WebP, and uses memory and disk caches.

## Errors and tests

API errors are converted to `ApiError` values for network, unauthorized, rate-limit, HTTP and malformed-response cases. User messages hide technical details and secrets. Wiremock tests cover success, 401/403, 429, timeouts, malformed JSON, account operations and pagination forms.
