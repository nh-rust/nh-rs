//! Same-origin routes. The service only sees typed IDs, queries and image paths.

use std::{collections::HashSet, net::IpAddr, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};
use zeroize::Zeroizing;

use super::{
    Appearance, AppearanceWrite, CommentsRequest, FavoriteRequest, UiEvent,
    auth::{Access, Auth, Denied},
};
use crate::{
    api::{ApiError, ApiHandle, Gallery, GalleryListItem, Tag, TagType},
    images::ImageLoaderHandle,
    settings::{LanguageSetting, ReaderMode, Settings, ThemeSetting},
    store::{self, HistoryEntry},
    ui::{i18n, library::RequestPlan, theme::Palette},
};

pub(super) struct Web {
    host: String,
    origin: String,
    pub(super) auth: Arc<Auth>,
    api: ApiHandle,
    images: ImageLoaderHandle,
    ui: mpsc::Sender<UiEvent>,
    // Only keep a small number of gallery details to avoid refetching on every progress update.
    galleries: moka::sync::Cache<u64, Arc<Gallery>>,
    artist_names: moka::sync::Cache<u64, Option<String>>,
}

impl Web {
    pub(super) fn new(
        host: String,
        origin: String,
        api: ApiHandle,
        images: ImageLoaderHandle,
        ui: mpsc::Sender<UiEvent>,
    ) -> Self {
        Self {
            host,
            origin,
            auth: Arc::new(Auth::new()),
            api,
            images,
            ui,
            galleries: moka::sync::Cache::builder()
                .max_capacity(32)
                .time_to_live(Duration::from_secs(300))
                .build(),
            artist_names: moka::sync::Cache::builder()
                .max_capacity(4096)
                .time_to_live(Duration::from_secs(300))
                .build(),
        }
    }

    async fn gallery(&self, id: u64) -> Result<Arc<Gallery>, Failure> {
        if id == 0 {
            return Err(Failure::NotFound);
        }
        if let Some(gallery) = self.galleries.get(&id) {
            return Ok(gallery);
        }
        let local = disk(move || crate::offline::local_gallery(id)).await?;
        let gallery = match local {
            Some(gallery) => gallery,
            None => self.api.gallery(id).await.map_err(Failure::from)?,
        };
        if gallery.id != id {
            return Err(Failure::Upstream);
        }
        let gallery = Arc::new(gallery);
        self.galleries.insert(id, gallery.clone());
        Ok(gallery)
    }

    async fn load_card_artists(&self, items: &[GalleryListItem]) {
        let mut ids = items
            .iter()
            .flat_map(|item| item.tag_ids.iter().copied())
            .filter(|id| !self.artist_names.contains_key(id))
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids.dedup();

        // Authors are optional: a slow or failed tag lookup must not hide the catalog.
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            for batch in ids.chunks(100) {
                let Ok(tags) = self.api.tags_by_ids(batch).await else {
                    break;
                };
                for tag in tags {
                    let name = (tag.is_artist() && !tag.name.trim().is_empty()).then_some(tag.name);
                    self.artist_names.insert(tag.id, name);
                }
            }
        })
        .await;
    }
}

pub(super) fn router(web: Arc<Web>) -> Router {
    Router::new()
        .route(
            "/",
            get(async || asset("text/html; charset=utf-8", include_str!("web/index.html"))),
        )
        .route(
            "/app.css",
            get(async || asset("text/css; charset=utf-8", include_str!("web/app.css"))),
        )
        .route(
            "/app.js",
            get(async || asset("text/javascript; charset=utf-8", include_str!("web/app.js"))),
        )
        .route(
            "/logo.png",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "image/png")],
                    &include_bytes!("../../assets/logo.png")[..],
                )
            }),
        )
        .route("/api/pair", post(pair))
        .route("/api/session", get(session))
        .route("/api/appearance", put(appearance))
        .route("/api/catalog", get(catalog))
        .route("/api/gallery/{id}", get(gallery))
        .route("/api/gallery/{id}/comments", get(comments))
        .route("/api/preview/{media}/{file}", get(preview))
        .route("/api/cover/{id}", get(gallery_cover))
        .route("/api/page-preview/{id}/{page}", get(page_preview))
        .route("/api/page/{id}/{page}", get(page))
        .route("/api/bookmarks", get(bookmarks))
        .route("/api/bookmarks/{id}", put(bookmark))
        .route("/api/favorites/{id}", get(favorite).put(set_favorite))
        .route("/api/history", get(history))
        .route("/api/history/{id}", put(progress))
        .fallback(async || Failure::NotFound)
        .layer(DefaultBodyLimit::max(2048))
        .layer(middleware::from_fn_with_state(web.clone(), gate))
        .with_state(web)
}

fn asset(content_type: &'static str, content: &'static str) -> Response {
    ([(header::CONTENT_TYPE, content_type)], content).into_response()
}

fn single<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

async fn gate(State(web): State<Arc<Web>>, mut request: Request, next: Next) -> Response {
    let mut response = match check(&web, &request) {
        Err(error) => error.into_response(),
        Ok(access) => {
            if let Some(access) = access {
                request.extensions_mut().insert(access);
            }
            match tokio::time::timeout(Duration::from_secs(30), next.run(request)).await {
                Ok(response) => response,
                Err(_) => Failure::Unavailable.into_response(),
            }
        }
    };
    let headers = response.headers_mut();
    for (name, value) in [
        ("cache-control", "no-store"),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("cross-origin-resource-policy", "same-origin"),
        (
            "content-security-policy",
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; form-action 'self'; base-uri 'none'",
        ),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

fn check(web: &Web, request: &Request) -> Result<Option<Access>, Failure> {
    let headers = request.headers();
    let path = request.uri().path();
    // Only origin-form requests on this exact IPv4 literal and port; no forwarded authority.
    if request.uri().authority().is_some()
        || single(headers, "host") != Some(web.host.as_str())
        || headers
            .keys()
            .any(|name| name == "forwarded" || name.as_str().starts_with("x-forwarded-"))
        || (headers.contains_key("origin")
            && single(headers, "origin") != Some(web.origin.as_str()))
    {
        return Err(Failure::Forbidden);
    }
    let read = matches!(*request.method(), Method::GET | Method::HEAD);
    let method = request.method();
    let allowed = match *method {
        Method::POST => path == "/api/pair",
        Method::PUT => {
            path == "/api/appearance"
                || path.starts_with("/api/bookmarks/")
                || path.starts_with("/api/favorites/")
                || path.starts_with("/api/history/")
        }
        _ => read,
    };
    if !allowed {
        return Err(Failure::Method);
    }
    if !path.starts_with("/api/") {
        return Ok(None);
    }
    if headers.contains_key("sec-fetch-site")
        && single(headers, "sec-fetch-site") != Some("same-origin")
    {
        return Err(Failure::Forbidden);
    }
    if !read {
        if single(headers, "origin") != Some(web.origin.as_str()) {
            return Err(Failure::Forbidden);
        }
        let json = single(headers, "content-type").and_then(|value| value.split(';').next());
        if !json.is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json")) {
            return Err(Failure::MediaType);
        }
    }
    if path == "/api/pair" && *method == Method::POST {
        return Ok(None);
    }
    let csrf = if read {
        None
    } else {
        Some(single(headers, "x-nh-csrf").ok_or(Failure::Forbidden)?)
    };
    let peer = *request
        .extensions()
        .get::<IpAddr>()
        .ok_or(Failure::Forbidden)?;
    let token = session_cookie(headers).ok_or(Failure::Unauthorized)?;
    // Periodic session checks must not keep an idle browser authorized.
    Ok(Some(web.auth.authorize(
        token,
        peer,
        csrf,
        path != "/api/session",
    )?))
}

const SESSION_COOKIE: &str = "nh_rs_lan";

fn session_cookie(headers: &HeaderMap) -> Option<&str> {
    let cookies = single(headers, "cookie")?;
    let mut tokens = cookies.split(';').filter_map(|cookie| {
        let (name, value) = cookie.trim().split_once('=')?;
        (name == SESSION_COOKIE).then_some(value)
    });
    let token = tokens.next()?;
    tokens.next().is_none().then_some(token)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairRequest {
    token: String,
}

async fn pair(
    State(web): State<Arc<Web>>,
    axum::Extension(peer): axum::Extension<IpAddr>,
    Json(request): Json<PairRequest>,
) -> Result<Response, Failure> {
    let token = Zeroizing::new(request.token);
    let session = web.auth.exchange(&token, peer)?;
    let mut cookie = HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={}; HttpOnly; SameSite=Strict; Path=/api/",
        session.expose_secret()
    ))
    .map_err(|_| Failure::Unavailable)?;
    cookie.set_sensitive(true);
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

#[derive(Serialize)]
struct Preferences {
    theme: ThemeSetting,
    language: LanguageSetting,
    locale: &'static str,
    colors: [String; 12],
    light: bool,
    scale: u32,
    reader_mode: ReaderMode,
    rtl: bool,
    tint: bool,
    catalog_dense: bool,
    animations: bool,
}

fn preferences(settings: Settings) -> Preferences {
    let palette = Palette::selected(settings.theme);
    let language = match settings.language {
        LanguageSetting::System => i18n::system_language(),
        explicit => explicit,
    };
    let colors = [
        palette.background,
        palette.surface,
        palette.elevated,
        palette.border,
        palette.text,
        palette.text_secondary,
        palette.accent,
        palette.on_accent,
        palette.reader_bg,
        palette.page_tint,
        palette.error,
        palette.accent_hover,
    ];
    Preferences {
        theme: settings.theme,
        language: settings.language,
        locale: if language == LanguageSetting::Russian {
            "ru"
        } else {
            "en"
        },
        colors: colors.map(|color| {
            let rgb: gpui::Rgba = color.into();
            let [r, g, b] = [rgb.r, rgb.g, rgb.b].map(|v| (v * 255.).round() as u8);
            format!("#{r:02x}{g:02x}{b:02x}")
        }),
        light: matches!(
            settings.theme,
            ThemeSetting::Light | ThemeSetting::Sepia | ThemeSetting::Sakura
        ),
        scale: settings.ui_scale.percent(),
        reader_mode: settings.reader_mode,
        rtl: settings.reader_rtl,
        tint: settings.page_tint_enabled,
        catalog_dense: settings.catalog_dense,
        animations: settings.animations_enabled,
    }
}

async fn session(
    State(web): State<Arc<Web>>,
    axum::Extension(access): axum::Extension<Access>,
) -> Result<Response, Failure> {
    let preferences = disk(|| preferences(Settings::load())).await?;
    let csrf = web.auth.csrf(access)?;
    Ok(
        Json(serde_json::json!({ "preferences": preferences, "csrf": csrf.expose_secret() }))
            .into_response(),
    )
}

async fn appearance(
    State(web): State<Arc<Web>>,
    axum::Extension(access): axum::Extension<Access>,
    Json(change): Json<Appearance>,
) -> Result<StatusCode, Failure> {
    if change.theme.is_none() && change.language.is_none() {
        return Err(Failure::Invalid);
    }
    let (reply, result) = oneshot::channel();
    web.ui
        .send(UiEvent::Appearance(AppearanceWrite {
            auth: web.auth.clone(),
            access,
            change,
            reply,
        }))
        .await
        .map_err(|_| Failure::Unavailable)?;
    result.await.map_err(|_| Failure::Unavailable)??;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct CatalogQuery {
    q: Option<String>,
    page: Option<u32>,
}

#[derive(Serialize)]
struct Card {
    id: u64,
    title: String,
    cover: Option<String>,
    pages: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    artists: Vec<String>,
    bookmarked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_page: Option<usize>,
}

fn bookmark_ids() -> HashSet<u64> {
    store::load_bookmarks()
        .into_iter()
        .map(|entry| entry.id)
        .collect()
}

fn artist_names(tags: Vec<Tag>) -> Vec<String> {
    tags.into_iter()
        .filter(|tag| tag.is_artist() && !tag.name.trim().is_empty())
        .map(|tag| tag.name)
        .collect()
}

async fn catalog(
    State(web): State<Arc<Web>>,
    Query(query): Query<CatalogQuery>,
) -> Result<Response, Failure> {
    let page = query.page.unwrap_or(1);
    let q = query.q.as_deref().unwrap_or_default().trim();
    if page == 0 || q.len() > 400 {
        return Err(Failure::Invalid);
    }
    let (filters, bookmarked) = disk(|| (Settings::load().filters, bookmark_ids())).await?;
    let list = RequestPlan::catalog(q, None, &filters)
        .request(&web.api, page, 25)
        .await?;
    web.load_card_artists(&list.result).await;
    let cards = list
        .result
        .into_iter()
        .map(|item| {
            let mut seen = HashSet::new();
            let artists = item
                .tag_ids
                .iter()
                .filter(|id| seen.insert(**id))
                .filter_map(|id| web.artist_names.get(id).flatten())
                .collect();
            Card {
                id: item.id,
                title: item.display_title().to_owned(),
                cover: item.thumbnail.as_deref().and_then(cover_url),
                pages: item.num_pages,
                artists,
                bookmarked: bookmarked.contains(&item.id),
                last_page: None,
            }
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({ "cards": cards, "page": page, "pages": list.num_pages.unwrap_or(page) })).into_response())
}

async fn gallery(State(web): State<Arc<Web>>, Path(id): Path<u64>) -> Result<Response, Failure> {
    let gallery = web.gallery(id).await?;
    let (bookmarked, last_page) =
        disk(move || (store::is_bookmarked(id), store::last_page_for(id))).await?;
    let tags = TagType::GALLERY_ORDER
        .iter()
        .filter_map(|kind| {
            let kind = kind.as_str();
            let names = gallery
                .tags
                .iter()
                .filter(|tag| tag.tag_type == kind && !tag.name.trim().is_empty())
                .map(|tag| tag.name.as_str())
                .collect::<Vec<_>>();
            (!names.is_empty()).then(|| serde_json::json!({ "kind": kind, "names": names }))
        })
        .collect::<Vec<_>>();
    let pages = gallery
        .pages
        .iter()
        .map(|page| [page.width, page.height])
        .collect::<Vec<_>>();
    Ok(Json(
        serde_json::json!({ "id": id, "title": gallery.display_title(), "cover": format!("/api/cover/{id}"),
        "pages": pages, "tags": tags, "bookmarked": bookmarked, "last_page": last_page }),
    )
    .into_response())
}

async fn bookmarks() -> Result<Json<Vec<Card>>, Failure> {
    Ok(Json(
        disk(|| {
            store::load_bookmarks()
                .into_iter()
                .map(|entry| Card {
                    id: entry.id,
                    title: entry.title,
                    cover: entry.thumbnail.as_deref().and_then(cover_url),
                    pages: entry.num_pages,
                    artists: artist_names(entry.tags.unwrap_or(entry.artists)),
                    bookmarked: true,
                    last_page: None,
                })
                .collect()
        })
        .await?,
    ))
}

async fn history() -> Result<Json<Vec<Card>>, Failure> {
    Ok(Json(
        disk(|| {
            let bookmarked = bookmark_ids();
            store::load_history()
                .into_iter()
                .map(|entry| Card {
                    id: entry.id,
                    title: entry.title,
                    cover: entry.thumbnail.as_deref().and_then(cover_url),
                    pages: entry.num_pages,
                    artists: artist_names(entry.tags.unwrap_or(entry.artists)),
                    bookmarked: bookmarked.contains(&entry.id),
                    last_page: Some(entry.last_page),
                })
                .collect()
        })
        .await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedChange {
    saved: bool,
}

async fn bookmark(
    State(web): State<Arc<Web>>,
    axum::Extension(access): axum::Extension<Access>,
    Path(id): Path<u64>,
    Json(change): Json<SavedChange>,
) -> Result<StatusCode, Failure> {
    let saved = if change.saved {
        Some(web.gallery(id).await?)
    } else {
        None
    };
    let auth = web.auth.clone();
    disk(move || {
        auth.commit(access, || match saved {
            Some(gallery) => store::add_bookmark(&gallery),
            None => store::remove_bookmark(id),
        })
    })
    .await??;
    let _ = web.ui.send(UiEvent::Bookmarks).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn favorite(
    State(web): State<Arc<Web>>,
    axum::Extension(access): axum::Extension<Access>,
    Path(id): Path<u64>,
) -> Result<Response, Failure> {
    request_favorite(&web, access, id, None).await
}

async fn set_favorite(
    State(web): State<Arc<Web>>,
    axum::Extension(access): axum::Extension<Access>,
    Path(id): Path<u64>,
    Json(change): Json<SavedChange>,
) -> Result<Response, Failure> {
    request_favorite(&web, access, id, Some(change.saved)).await
}

async fn request_favorite(
    web: &Web,
    access: Access,
    id: u64,
    saved: Option<bool>,
) -> Result<Response, Failure> {
    if id == 0 {
        return Err(Failure::NotFound);
    }
    let (reply, result) = oneshot::channel();
    web.ui
        .send(UiEvent::Favorite(FavoriteRequest {
            auth: web.auth.clone(),
            access,
            id,
            saved,
            reply,
        }))
        .await
        .map_err(|_| Failure::Unavailable)?;
    let favorite = result.await.map_err(|_| Failure::Unavailable)??;
    Ok(Json(favorite.map(|state| state.favorited)).into_response())
}

#[derive(Deserialize)]
struct CommentsQuery {
    page: Option<u32>,
}

#[derive(Serialize)]
struct CommentRow {
    author: String,
    body: String,
    post_date: i64,
}

#[derive(Serialize)]
struct CommentsPage {
    comments: Vec<CommentRow>,
    pages: u32,
}

async fn comments(
    State(web): State<Arc<Web>>,
    axum::Extension(access): axum::Extension<Access>,
    Path(id): Path<u64>,
    Query(query): Query<CommentsQuery>,
) -> Result<Json<Option<CommentsPage>>, Failure> {
    let page = query.page.unwrap_or(1);
    if id == 0 || page == 0 {
        return Err(Failure::Invalid);
    }
    let (reply, result) = oneshot::channel();
    web.ui
        .send(UiEvent::Comments(CommentsRequest {
            auth: web.auth.clone(),
            access,
            id,
            page,
            reply,
        }))
        .await
        .map_err(|_| Failure::Unavailable)?;
    let result = result.await;
    if !web.auth.is_authorized(access) {
        return Err(Failure::Unauthorized);
    }
    let page = result
        .map_err(|_| Failure::Unavailable)??
        .map(|response| CommentsPage {
            comments: response
                .result
                .into_iter()
                .map(|comment| CommentRow {
                    author: comment.poster.username,
                    body: comment.body,
                    post_date: comment.post_date,
                })
                .collect(),
            pages: response.num_pages.unwrap_or(page).max(1),
        });
    Ok(Json(page))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Progress {
    page: usize,
}

async fn progress(
    State(web): State<Arc<Web>>,
    axum::Extension(access): axum::Extension<Access>,
    Path(id): Path<u64>,
    Json(change): Json<Progress>,
) -> Result<StatusCode, Failure> {
    let gallery = web.gallery(id).await?;
    if !(1..=gallery.pages.len()).contains(&change.page) {
        return Err(Failure::Invalid);
    }
    let auth = web.auth.clone();
    let entry = disk(move || {
        auth.commit(access, || {
            let entry = HistoryEntry {
                id,
                title: gallery.display_title().to_owned(),
                num_pages: gallery.num_pages.max(gallery.pages.len() as u32),
                last_page: change.page,
                thumbnail: gallery.preview_path().map(str::to_owned),
                artists: gallery.artists(),
                tags: Some(gallery.tags.clone()),
                updated_at: store::now_secs(),
            };
            store::record_reading(entry.clone())?;
            Ok(entry)
        })
    })
    .await??;
    let _ = web.ui.send(UiEvent::History(entry)).await;
    Ok(StatusCode::NO_CONTENT)
}

fn cover_url(path: &str) -> Option<String> {
    let (media, file) = image_parts(path)?;
    valid_image_path(media, file, ImageKind::Cover).then(|| format!("/api/preview/{media}/{file}"))
}

fn image_parts(path: &str) -> Option<(&str, &str)> {
    path.trim_start_matches('/')
        .strip_prefix("galleries/")?
        .split_once('/')
}

#[derive(Clone, Copy)]
enum ImageKind {
    Cover,
    Thumbnail,
    Page,
}

fn valid_image_path(media: &str, file: &str, kind: ImageKind) -> bool {
    let Some((name, ext)) = file.split_once('.') else {
        return false;
    };
    let digits =
        |value: &str| (1..=24).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit());
    digits(media)
        && ["jpg", "jpeg", "png", "gif", "webp"]
            .iter()
            .any(|format| ext.eq_ignore_ascii_case(format))
        && match kind {
            ImageKind::Cover => matches!(name, "thumb" | "cover"),
            ImageKind::Thumbnail => digits(name.strip_suffix('t').unwrap_or(name)),
            ImageKind::Page => digits(name),
        }
}

async fn preview(
    State(web): State<Arc<Web>>,
    Path((media, file)): Path<(String, String)>,
) -> Result<Response, Failure> {
    gallery_image(&web, &format!("galleries/{media}/{file}"), ImageKind::Cover).await
}

async fn gallery_cover(
    State(web): State<Arc<Web>>,
    Path(id): Path<u64>,
) -> Result<Response, Failure> {
    let gallery = web.gallery(id).await?;
    if let Some(image) = local_thumbnail(&web, id, 0).await? {
        return Ok(image);
    }
    let mut last_error = Failure::NotFound;
    for image in [&gallery.cover, &gallery.thumbnail].into_iter().flatten() {
        match gallery_image(&web, &image.path, ImageKind::Cover).await {
            Ok(response) => return Ok(response),
            Err(error) => last_error = error,
        }
    }
    if let Some(first) = gallery.pages.first() {
        return gallery_image(&web, &first.path, ImageKind::Page).await;
    }
    Err(last_error)
}

async fn page_preview(
    State(web): State<Arc<Web>>,
    Path((id, number)): Path<(u64, usize)>,
) -> Result<Response, Failure> {
    let gallery = web.gallery(id).await?;
    let index = number.checked_sub(1).ok_or(Failure::NotFound)?;
    let item = gallery.pages.get(index).ok_or(Failure::NotFound)?;
    if let Some(image) = local_thumbnail(&web, id, index).await? {
        return Ok(image);
    }
    if let Some(thumbnail) = &item.thumbnail
        && let Ok(image) = gallery_image(&web, thumbnail, ImageKind::Thumbnail).await
    {
        return Ok(image);
    }
    gallery_image(&web, &item.path, ImageKind::Page).await
}

async fn local_thumbnail(web: &Web, id: u64, index: usize) -> Result<Option<Response>, Failure> {
    let images = web.images.clone();
    disk(move || {
        images
            .preview_from_offline(id, index)
            .and_then(|bytes| render_image(bytes).ok())
    })
    .await
}

async fn page(
    State(web): State<Arc<Web>>,
    Path((id, number)): Path<(u64, usize)>,
) -> Result<Response, Failure> {
    let gallery = web.gallery(id).await?;
    let index = number.checked_sub(1).ok_or(Failure::NotFound)?;
    let item = gallery.pages.get(index).ok_or(Failure::NotFound)?;
    gallery_image(&web, &item.path, ImageKind::Page).await
}

async fn gallery_image(web: &Web, path: &str, kind: ImageKind) -> Result<Response, Failure> {
    let (media, file) = image_parts(path).ok_or(Failure::NotFound)?;
    if !valid_image_path(media, file, kind) {
        return Err(Failure::NotFound);
    }
    let bytes = match kind {
        ImageKind::Page => web.images.load_raw(path).await,
        ImageKind::Cover | ImageKind::Thumbnail => web.images.load_raw_preview(path).await,
    };
    render_image(bytes.map_err(|error| match error {
        crate::images::ImageError::Status(404) => Failure::NotFound,
        _ => Failure::Upstream,
    })?)
}

fn render_image(bytes: Vec<u8>) -> Result<Response, Failure> {
    let content_type = match image::guess_format(&bytes) {
        Ok(image::ImageFormat::Jpeg) => "image/jpeg",
        Ok(image::ImageFormat::Png) => "image/png",
        Ok(image::ImageFormat::Gif) => "image/gif",
        Ok(image::ImageFormat::WebP) => "image/webp",
        _ => return Err(Failure::Upstream),
    };
    Ok(([(header::CONTENT_TYPE, content_type)], Body::from(bytes)).into_response())
}

async fn disk<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static) -> Result<T, Failure> {
    tokio::task::spawn_blocking(read)
        .await
        .map_err(|_| Failure::Unavailable)
}

enum Failure {
    Invalid,
    Unauthorized,
    Forbidden,
    NotFound,
    Method,
    MediaType,
    Busy(Option<u64>),
    Upstream,
    Unavailable,
}

impl From<ApiError> for Failure {
    fn from(error: ApiError) -> Self {
        match error {
            ApiError::Http { status: 404, .. } => Self::NotFound,
            ApiError::RateLimited { retry_after } => Self::Busy(retry_after),
            _ => Self::Upstream,
        }
    }
}

impl From<Denied> for Failure {
    fn from(error: Denied) -> Self {
        match error {
            Denied::Invalid => Self::Unauthorized,
            Denied::Forbidden => Self::Forbidden,
            Denied::Busy => Self::Busy(Some(10)),
            Denied::Unavailable => Self::Unavailable,
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Invalid => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Method => StatusCode::METHOD_NOT_ALLOWED,
            Self::MediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::Busy(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Upstream => StatusCode::BAD_GATEWAY,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        };
        let mut response = status.into_response();
        if let Self::Busy(Some(seconds)) = self
            && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, value);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::mock::MockMangaApi;
    use axum::body::to_bytes;
    use hyper::service::Service as _;
    use hyper_util::service::TowerToHyperService;

    const HOST: &str = "192.168.5.1:12345";
    const ORIGIN: &str = "http://192.168.5.1:12345";

    fn request(method: Method, path: &str) -> Request {
        Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, HOST)
            .extension("192.168.5.2".parse::<IpAddr>().unwrap())
            .body(Body::empty())
            .unwrap()
    }

    fn json(request: &mut Request, body: serde_json::Value) {
        request
            .headers_mut()
            .insert(header::ORIGIN, HeaderValue::from_static(ORIGIN));
        request.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        *request.body_mut() = Body::from(body.to_string());
    }

    #[tokio::test]
    async fn browser_routes_require_pairing_same_origin_and_csrf() {
        let (ui, mut events) = mpsc::channel(1);
        let web = Arc::new(Web::new(
            HOST.to_owned(),
            ORIGIN.to_owned(),
            Arc::new(MockMangaApi::new()),
            Arc::new(crate::images::ImageLoader::new(
                1024,
                crate::network::Network::new(Default::default()),
            )),
            ui,
        ));
        let app = TowerToHyperService::new(router(web.clone()));
        let get_session = || request(Method::GET, "/api/session");
        assert_eq!(
            app.call(get_session()).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let mut foreign_host = request(Method::GET, "/");
        foreign_host
            .headers_mut()
            .insert(header::HOST, HeaderValue::from_static("other.example"));
        assert_eq!(
            app.call(foreign_host).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let mut proxied = request(Method::GET, "/");
        proxied
            .headers_mut()
            .insert("x-forwarded-for", HeaderValue::from_static("192.168.5.2"));
        assert_eq!(
            app.call(proxied).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.call(request(Method::OPTIONS, "/api/appearance"))
                .await
                .unwrap()
                .status(),
            StatusCode::METHOD_NOT_ALLOWED
        );

        let token = web.auth.issue_pair().unwrap();
        let pair_request = || {
            let mut request = request(Method::POST, "/api/pair");
            json(
                &mut request,
                serde_json::json!({ "token": token.expose_secret() }),
            );
            request
        };
        let mut cross_site = pair_request();
        cross_site.headers_mut().insert(
            header::ORIGIN,
            HeaderValue::from_static("http://other.example"),
        );
        assert_eq!(
            app.call(cross_site).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let pairing = app.call(pair_request()).await.unwrap();
        assert_eq!(pairing.status(), StatusCode::NO_CONTENT);
        let cookie = pairing.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(cookie.contains("HttpOnly; SameSite=Strict; Path=/api/"));
        assert!(!cookie.contains(token.expose_secret()));
        assert!(
            !pairing
                .headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );
        assert_eq!(pairing.headers()[header::CACHE_CONTROL], "no-store");
        let cookie = HeaderValue::from_str(cookie.split(';').next().unwrap()).unwrap();
        assert_eq!(
            app.call(pair_request()).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );

        let authenticated = |mut request: Request| {
            request.headers_mut().insert(header::COOKIE, cookie.clone());
            request
        };
        let response = app.call(authenticated(get_session())).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body.as_object().unwrap().len(), 2);
        for forbidden in ["proxy", "api_key", "secret_backend", "export_dir"] {
            assert!(body["preferences"].get(forbidden).is_none());
        }
        let csrf = body["csrf"].as_str().unwrap();
        let gallery = app
            .call(authenticated(request(Method::GET, "/api/gallery/1")))
            .await
            .unwrap();
        let gallery: serde_json::Value =
            serde_json::from_slice(&to_bytes(gallery.into_body(), 8192).await.unwrap()).unwrap();
        let kinds = gallery["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|group| group["kind"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            kinds,
            [
                "artist",
                "group",
                "parody",
                "character",
                "tag",
                "category",
                "language"
            ]
        );

        let comments_path = "/api/gallery/1/comments";
        assert_eq!(
            app.call(request(Method::GET, comments_path))
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            app.call(authenticated(request(Method::POST, comments_path)))
                .await
                .unwrap()
                .status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
        assert_eq!(
            app.call(authenticated(request(
                Method::GET,
                "/api/gallery/1/comments?page=0"
            )))
            .await
            .unwrap()
            .status(),
            StatusCode::BAD_REQUEST
        );
        for (path, key, expected) in [
            (comments_path, Some("mock-account-key"), 1),
            (
                "/api/gallery/1/comments?page=2",
                Some("mock-account-key"),
                0,
            ),
            (comments_path, None, 0),
        ] {
            let response = app.call(authenticated(request(Method::GET, path)));
            let desktop = async {
                let UiEvent::Comments(comments) = events.recv().await.unwrap() else {
                    panic!("expected comments request")
                };
                comments
                    .run(web.api.clone(), key.map(secrecy::SecretString::from))
                    .await;
            };
            let (response, ()) = tokio::join!(response, desktop);
            let response = response.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = to_bytes(response.into_body(), 2048).await.unwrap();
            let page: serde_json::Value = serde_json::from_slice(&body).unwrap();
            if key.is_none() {
                assert!(page.is_null());
            } else {
                assert_eq!(page["pages"], 1);
                let comments = page["comments"].as_array().unwrap();
                assert_eq!(comments.len(), expected);
                for comment in comments {
                    assert!(comment["author"].is_string());
                    assert_eq!(comment["body"], "A sample comment on a demo gallery.");
                    assert_eq!(comment["post_date"], 1_700_000_000);
                    assert_eq!(comment.as_object().unwrap().len(), 3);
                }
            }
        }

        let favorite_path = "/api/favorites/1";
        for saved in [None, Some(true), Some(false)] {
            let mut favorite = authenticated(request(
                if saved.is_some() {
                    Method::PUT
                } else {
                    Method::GET
                },
                favorite_path,
            ));
            if let Some(saved) = saved {
                json(&mut favorite, serde_json::json!({ "saved": saved }));
                let mut missing_csrf = authenticated(request(Method::PUT, favorite_path));
                json(&mut missing_csrf, serde_json::json!({ "saved": saved }));
                assert_eq!(
                    app.call(missing_csrf).await.unwrap().status(),
                    StatusCode::FORBIDDEN
                );
                favorite
                    .headers_mut()
                    .insert("x-nh-csrf", HeaderValue::from_str(csrf).unwrap());
            }
            let response = app.call(favorite);
            let desktop = async {
                let UiEvent::Favorite(favorite) = events.recv().await.unwrap() else {
                    panic!("expected favorite request")
                };
                let key = secrecy::SecretString::from("mock-account-key");
                let changed = favorite.run(web.api.clone(), Some(key.clone())).await;
                assert_eq!(changed, saved.map(|_| 1));
                assert_eq!(
                    web.api.favorite(&key, 1, None).await.unwrap().favorited,
                    saved.unwrap_or(false)
                );
            };
            let (response, ()) = tokio::join!(response, desktop);
            let response = response.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                to_bytes(response.into_body(), 128).await.unwrap(),
                saved.unwrap_or(false).to_string()
            );
        }
        let change = || {
            let mut request = authenticated(request(Method::PUT, "/api/appearance"));
            json(&mut request, serde_json::json!({ "theme": "matcha" }));
            request
        };
        assert_eq!(
            app.call(change()).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let mut no_origin = change();
        no_origin.headers_mut().remove(header::ORIGIN);
        assert_eq!(
            app.call(no_origin).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let mut wrong_body = change();
        wrong_body
            .headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
        assert_eq!(
            app.call(wrong_body).await.unwrap().status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        let mut wrong_csrf = change();
        wrong_csrf
            .headers_mut()
            .insert("x-nh-csrf", HeaderValue::from_static("incorrect"));
        assert_eq!(
            app.call(wrong_csrf).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.call(authenticated(request(Method::GET, "/api/appearance")))
                .await
                .unwrap()
                .status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
        let mut allowed = change();
        allowed
            .headers_mut()
            .insert("x-nh-csrf", HeaderValue::from_str(csrf).unwrap());
        let response = app.call(allowed);
        let ui = async {
            let UiEvent::Appearance(write) = events.recv().await.unwrap() else {
                panic!("expected appearance")
            };
            write.apply(|change| {
                assert_eq!(change.theme, Some(ThemeSetting::Matcha));
                Ok(())
            });
        };
        let (response, ()) = tokio::join!(response, ui);
        assert_eq!(response.unwrap().status(), StatusCode::NO_CONTENT);
        web.auth.revoke(false);
        assert_eq!(
            app.call(authenticated(get_session()))
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
    }

    #[test]
    fn only_expected_cdn_image_paths_and_formats_are_served() {
        assert_eq!(
            cover_url("galleries/42/thumb.jpg").as_deref(),
            Some("/api/preview/42/thumb.jpg")
        );
        assert_eq!(
            cover_url("/galleries/42/thumb.JPG").as_deref(),
            Some("/api/preview/42/thumb.JPG")
        );
        for path in [
            "https://example.test/",
            "galleries/42/../thumb.jpg",
            "galleries/42/cover.gif?a=b",
            "galleries/42/cover.svg",
            "galleries/%2e/cover.jpg",
            "galleries/42/0.jpg",
        ] {
            assert!(cover_url(path).is_none());
        }
        assert!(valid_image_path("42", "10.webp", ImageKind::Page));
        assert!(valid_image_path("42", "10t.webp", ImageKind::Thumbnail));
        assert!(!valid_image_path("42", "10t.webp", ImageKind::Page));
        assert!(!valid_image_path("42", "10t.webp", ImageKind::Cover));
        assert!(render_image(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec()).is_err());
    }
}
