//! Клиент nhentai API v2 (§2 `AGENTS.md`).
//!
//! HTTP — `reqwest` с `rustls-tls`. Заголовки авторизации помечаются
//! `set_sensitive(true)`; ключ не логируется (§6).
//!
//! Базовый URL задаётся через `NH_RS_API_BASE_URL` (по умолчанию —
//! `https://nhentai.net/api/v2/`); это позволяет тестам и dev-сборкам
//! работать против локального mock-сервера без изменения кода.
//!
//! Клиентский rate limit: token bucket (по умолчанию 120 запросов / 60 с —
//! как во внутренних лимитерах клиентских библиотек, §2.1). Пустой бакет —
//! отказ [`ApiError::RateLimited`] без сетевого запроса и без повторов.
//! Серверный 429 обрабатывается: `Retry-After` записывается в ошибку (§2.1);
//! при коротком ожидании (≤ [`MAX_AUTO_RETRY_SECS`]) клиент выждет его и
//! повторит запрос один раз — `tokio::time::sleep` работает поверх
//! [`async_compat::Compat`], потому что у tokio включена фича `time`
//! (fallback-рантайм Compat строится с `enable_all()`). Долгое ожидание
//! возвращается в UI как ошибка с кнопкой «Повторить».
//!
//! reqwest-фьючерсы оборачиваются в [`async_compat::Compat`], чтобы их можно
//! было запускать на исполнителе GPUI (раздел 7 `AGENTS.md`).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use reqwest::header::HeaderValue;
use secrecy::SecretString;
use serde::de::DeserializeOwned;

use super::error::ApiError;
use super::models::TagType;
use super::{
    AuthenticatedClient, GalleryFuture, GalleryListFuture, MangaApi, TagListFuture,
    ValidateKeyFuture,
};

/// Базовый URL API по умолчанию (§2.1).
pub const DEFAULT_BASE_URL: &str = "https://nhentai.net/api/v2/";

/// Вместимость token bucket по умолчанию: 120 запросов (§2.1 — клиентские
/// библиотеки используют внутренние token bucket, например 120 / 60 секунд).
pub const DEFAULT_RATE_CAPACITY: f64 = 120.0;

/// Период пополнения token bucket по умолчанию, секунды.
pub const DEFAULT_RATE_PERIOD_SECS: f64 = 60.0;

/// Потолок `Retry-After` для автоматического повтора при 429, секунды.
///
/// Долгое ожидание возвращается в UI как ошибка (кнопка «Повторить»): клиент
/// не блокирует запрос надолго (§2.1: уважать `Retry-After`, не создавать
/// нагрузку). Автоматический повтор — не больше одного раза.
const MAX_AUTO_RETRY_SECS: u64 = 5;

const MAX_JSON_BYTES: usize = 4 * 1024 * 1024;
const MAX_ERROR_BYTES: usize = 64 * 1024;

/// Token bucket: клиентское ограничение частоты запросов (§2.1).
///
/// Пустой бакет — `try_acquire` возвращает число секунд до появления токена:
/// запрос отклоняется локально, без обращения к сервису.
struct TokenBucket {
    capacity: f64,
    tokens: f64,
    /// Токенов в секунду (вместимость / период).
    refill_per_sec: f64,
    last: Instant,
    blocked_until: Option<Instant>,
    recent_requests: VecDeque<Instant>,
    requests_at_last_429: Option<usize>,
}

impl TokenBucket {
    fn new(capacity: f64, period_secs: f64) -> Self {
        Self {
            capacity,
            tokens: capacity,
            refill_per_sec: capacity / period_secs,
            last: Instant::now(),
            blocked_until: None,
            recent_requests: VecDeque::new(),
            requests_at_last_429: None,
        }
    }

    /// Берёт один токен. `Err(секунды)` — бакет пуст: повторить позже.
    fn try_acquire(&mut self) -> Result<(), u64> {
        let now = Instant::now();
        if let Some(until) = self.blocked_until.filter(|until| *until > now) {
            return Err((until - now).as_secs_f64().ceil() as u64);
        }
        let elapsed = now.duration_since(self.last).as_secs_f64();
        self.tokens = (self.tokens + elapsed * self.refill_per_sec).min(self.capacity);
        self.last = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            while self
                .recent_requests
                .front()
                .is_some_and(|time| now.duration_since(*time).as_secs() >= 60)
            {
                self.recent_requests.pop_front();
            }
            self.recent_requests.push_back(now);
            Ok(())
        } else {
            let missing = 1.0 - self.tokens;
            let wait = (missing / self.refill_per_sec).ceil() as u64;
            Err(wait.max(1))
        }
    }
}

/// Реальный клиент nhentai API.
pub struct NhentaiClient {
    network: crate::network::Network,
    base_url: String,
    limiter: Arc<Mutex<TokenBucket>>,
}

impl NhentaiClient {
    fn search_params(query: &str, page: u32, sort: Option<&str>) -> Vec<(&'static str, String)> {
        let mut params = vec![("query", query.to_owned()), ("page", page.to_string())];
        if let Some(sort) = sort {
            params.push(("sort", sort.to_owned()));
        }
        params
    }

    fn account_json<T: DeserializeOwned + Send + 'static>(
        &self,
        key: &SecretString,
        method: reqwest::Method,
        route: &str,
        query: impl serde::Serialize + Send + Sync + 'static,
    ) -> super::AccountFuture<T> {
        let http = self.network.api();
        let limiter = self.limiter.clone();
        let url = format!("{}{route}", self.base_url);
        let key = key.clone();
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            let header = Self::key_header(key)?;
            let response = Self::send(&limiter, || {
                http.request(method.clone(), &url)
                    .header(reqwest::header::AUTHORIZATION, header.clone())
                    .query(&query)
            })
            .await
            .map_err(ApiError::redact_server_details)?;
            Self::json(response).await
        }))
    }

    fn key_header(key: SecretString) -> Result<HeaderValue, ApiError> {
        let value = zeroize::Zeroizing::new(AuthenticatedClient::new(key).auth_header_value());
        let mut header =
            HeaderValue::from_str(&value).map_err(|err| ApiError::BadResponse(err.to_string()))?;
        header.set_sensitive(true);
        Ok(header)
    }

    /// Базовый URL API, в том числе для диагностики подключения.
    pub(crate) fn base_url() -> String {
        std::env::var("NH_RS_API_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string())
    }

    /// Создаёт автономный клиент с системными настройками сети.
    pub fn new() -> Self {
        Self::with_network(crate::network::Network::new(Default::default()))
    }

    /// Использует общее подключение приложения; лимит API сохраняется при смене прокси.
    pub(crate) fn with_network(network: crate::network::Network) -> Self {
        Self::build(
            Self::base_url(),
            network,
            DEFAULT_RATE_CAPACITY,
            DEFAULT_RATE_PERIOD_SECS,
        )
    }

    /// Создаёт клиент с указанным базовым URL для тестов.
    #[cfg(test)]
    pub fn with_base_url(base_url: &str) -> Self {
        Self::with_rate_limit(base_url, DEFAULT_RATE_CAPACITY, DEFAULT_RATE_PERIOD_SECS)
    }

    /// Создаёт клиент с базовым URL и таймаутом запросов (тесты, §11).
    #[cfg(test)]
    pub fn with_base_url_and_timeout(base_url: &str, timeout: std::time::Duration) -> Self {
        Self::build(
            base_url.to_owned(),
            crate::network::Network::for_tests(timeout),
            DEFAULT_RATE_CAPACITY,
            DEFAULT_RATE_PERIOD_SECS,
        )
    }

    /// Создаёт клиент с настраиваемым rate limit (тесты бакета).
    #[cfg(test)]
    pub fn with_rate_limit(base_url: &str, capacity: f64, period_secs: f64) -> Self {
        Self::build(
            base_url.to_owned(),
            crate::network::Network::for_tests(std::time::Duration::from_secs(20)),
            capacity,
            period_secs,
        )
    }

    fn build(
        base_url: String,
        network: crate::network::Network,
        capacity: f64,
        period_secs: f64,
    ) -> Self {
        Self {
            network,
            base_url,
            limiter: Arc::new(Mutex::new(TokenBucket::new(capacity, period_secs))),
        }
    }

    /// Отправляет запрос через token bucket с автоповтором при 429 (§2.1).
    ///
    /// `make_request` строит новый [`reqwest::RequestBuilder`] для каждой
    /// попытки (билдер не `Clone`). Пустой бакет — локальный
    /// [`ApiError::RateLimited`] без сетевого запроса и без повторов. На
    /// не-2xx статусе ошибка классифицируется через [`ApiError::from_response`],
    /// для 429 сохраняется полный интервал `Retry-After`. Если ожидание короткое (≤
    /// [`MAX_AUTO_RETRY_SECS`]) — клиент выждет его и повторит запрос один
    /// раз, иначе ошибка уходит в UI.
    async fn send(
        limiter: &Mutex<TokenBucket>,
        make_request: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, ApiError> {
        let mut auto_retried = false;
        loop {
            {
                let mut bucket = limiter.lock().unwrap_or_else(|err| err.into_inner());
                bucket.try_acquire().map_err(|secs| ApiError::RateLimited {
                    retry_after: Some(secs),
                })?;
            }

            let response = make_request().send().await.map_err(|error| {
                if crate::network::proxy_auth_required(&error) {
                    ApiError::ProxyAuth
                } else {
                    ApiError::Network(error.without_url())
                }
            })?;
            let status = response.status();
            if status.is_success() {
                return Ok(response);
            }
            if status == reqwest::StatusCode::PROXY_AUTHENTICATION_REQUIRED {
                return Err(ApiError::ProxyAuth);
            }

            let retry_after = response
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok());
            if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                let mut bucket = limiter.lock().unwrap_or_else(|err| err.into_inner());
                bucket.requests_at_last_429 = Some(bucket.recent_requests.len());
                let delay = std::time::Duration::from_secs(retry_after.unwrap_or(15));
                if let Some(until) = Instant::now().checked_add(delay) {
                    bucket.blocked_until = bucket.blocked_until.max(Some(until));
                }
            }
            // Preserve status and Retry-After even if the optional error body is oversized.
            let body = crate::network::read_body(response, MAX_ERROR_BYTES)
                .await
                .unwrap_or_default();
            let err = ApiError::from_response(status, &String::from_utf8_lossy(&body))
                .with_retry_after(retry_after);

            // Серверный 429 с коротким `Retry-After`: уважаем заголовок и
            // повторяем один раз (§2.1). Долгое ожидание — не автоматический
            // повтор: UI покажет сообщение с кнопкой «Повторить».
            let retry_secs = match &err {
                ApiError::RateLimited {
                    retry_after: Some(secs),
                } if !auto_retried => Some(*secs),
                _ => None,
            };
            if let Some(secs) = retry_secs.filter(|secs| *secs <= MAX_AUTO_RETRY_SECS) {
                auto_retried = true;
                tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
                continue;
            }
            return Err(err);
        }
    }

    /// Разбирает JSON-тело успешного ответа (§2.1: битый JSON —
    /// [`ApiError::BadResponse`], не паника).
    async fn json<T: DeserializeOwned>(response: reqwest::Response) -> Result<T, ApiError> {
        let bytes = crate::network::read_body(response, MAX_JSON_BYTES)
            .await
            .map_err(|err| match err {
                crate::network::BodyError::Read(source) => ApiError::Network(source),
                crate::network::BodyError::TooLarge => ApiError::BadResponse(err.to_string()),
            })?;
        // Serde diagnostics can quote values from the body. Keep the previous generic error.
        serde_json::from_slice(&bytes)
            .map_err(|_| ApiError::BadResponse("error decoding response body".into()))
    }
}

impl Default for NhentaiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl MangaApi for NhentaiClient {
    fn requests_at_last_429(&self) -> Option<usize> {
        self.limiter
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .requests_at_last_429
    }

    fn favorites(&self, key: &SecretString, page: u32) -> GalleryListFuture {
        self.account_json(key, reqwest::Method::GET, "favorites", vec![("page", page)])
    }

    fn favorite(
        &self,
        key: &SecretString,
        id: u64,
        set: Option<bool>,
    ) -> super::AccountFuture<super::models::Favorite> {
        let method = match set {
            None => reqwest::Method::GET,
            Some(true) => reqwest::Method::POST,
            Some(false) => reqwest::Method::DELETE,
        };
        self.account_json(
            key,
            method,
            &format!("galleries/{id}/favorite"),
            Vec::<(&str, u32)>::new(),
        )
    }

    fn comments(
        &self,
        key: &SecretString,
        id: u64,
        page: u32,
    ) -> super::AccountFuture<super::Pagination<super::models::Comment>> {
        self.account_json(
            key,
            reqwest::Method::GET,
            &format!("galleries/{id}/comments"),
            vec![("page", page), ("per_page", 20)],
        )
    }

    fn profile(
        &self,
        key: &SecretString,
        user: Option<(u64, &str)>,
    ) -> super::AccountFuture<super::models::PublicProfile> {
        let route = match user {
            None => "user".into(),
            Some((id, slug)) => {
                let mut url = reqwest::Url::parse("https://nhentai.net/users/").expect("valid URL");
                url.path_segments_mut()
                    .expect("hierarchical URL")
                    .pop_if_empty()
                    .push(&id.to_string())
                    .push(slug);
                url.path().trim_start_matches('/').to_owned()
            }
        };
        self.account_json(key, reqwest::Method::GET, &route, Vec::<(&str, u32)>::new())
    }

    fn validate_key(&self, key: &SecretString) -> ValidateKeyFuture {
        // Копируем данные во фьючерс, чтобы он был 'static (trait-объект
        // `dyn Future + Send` требует 'static по умолчанию).
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        let key = key.clone();
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            let url = format!("{}user", base_url);
            // Ключ раскрывается только здесь — в момент построения заголовка (§6).
            // `HeaderValue::set_sensitive(true)` — значение не попадёт в логи
            // reqwest/http (§6 «Запреты»).
            let header = Self::key_header(key)?;

            // Билдер строится в замыкании: `RequestBuilder` не `Clone`, а
            // повтор при 429 требует нового билдера (§2.1).
            Self::send(&limiter, move || {
                http.get(&url).header("Authorization", header.clone())
            })
            .await?;
            // Тело профиля не разбираем: важен только факт 200 (§2.1).
            Ok(true)
        }))
    }

    fn list_galleries(&self, page: u32, per_page: Option<u32>) -> GalleryListFuture {
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            // Каталог: `page` (1-based) + `per_page` (до 100, §2.2).
            let mut query = vec![("page".to_string(), page.to_string())];
            if let Some(per_page) = per_page {
                query.push(("per_page".to_string(), per_page.to_string()));
            }
            let url = format!("{}galleries", base_url);
            let response = Self::send(&limiter, move || http.get(&url).query(&query)).await?;
            Self::json(response).await
        }))
    }

    fn search_with_key(
        &self,
        key: &SecretString,
        query: &str,
        page: u32,
        sort: Option<&str>,
    ) -> GalleryListFuture {
        let params = Self::search_params(query, page, sort);
        self.account_json(key, reqwest::Method::GET, "search", params)
    }

    fn search(&self, query: &str, page: u32, sort: Option<&str>) -> GalleryListFuture {
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        let params = Self::search_params(query, page, sort);
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            let url = format!("{}search", base_url);
            let response = Self::send(&limiter, move || http.get(&url).query(&params)).await?;
            Self::json(response).await
        }))
    }

    fn gallery(&self, id: u64) -> GalleryFuture {
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            // Детали: страницы входят в объект галереи (§2.2).
            let url = format!("{}galleries/{id}", base_url);
            let response = Self::send(&limiter, move || http.get(&url)).await?;
            Self::json(response).await
        }))
    }

    fn popular(&self) -> GalleryListFuture {
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            // эндпоинт может вернуть конверт или «голый» массив — лояльный
            // десериализатор [`Pagination`] принимает обе формы (§2.2).
            let url = format!("{}galleries/popular", base_url);
            let response = Self::send(&limiter, move || http.get(&url)).await?;
            Self::json(response).await
        }))
    }

    #[cfg(test)]
    fn random(&self) -> super::RandomGalleryFuture {
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            let url = format!("{}galleries/random", base_url);
            let response = Self::send(&limiter, move || http.get(&url)).await?;
            Self::json(response).await
        }))
    }

    fn list_tags(&self, tag_type: TagType, page: u32, per_page: Option<u32>) -> TagListFuture {
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        // Тип тега — часть URL-пути (`GET /tags/{type}`), значения фиксированы
        // ([`TagType::as_str`]) — пользовательского ввода в пути нет.
        let tag_type = tag_type.as_str().to_string();
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            // `page` (1-based) + `per_page`; серверное значение по умолчанию —
            // 120 (этап 7a). Публичный read-эндпоинт: авторизация не нужна.
            let mut query = vec![("page".to_string(), page.to_string())];
            if let Some(per_page) = per_page {
                query.push(("per_page".to_string(), per_page.to_string()));
            }
            let url = format!("{}tags/{tag_type}", base_url);
            let response = Self::send(&limiter, move || http.get(&url).query(&query)).await?;
            Self::json(response).await
        }))
    }

    fn tags_by_ids(&self, ids: &[u64]) -> crate::api::TagsByIdFuture {
        let http = self.network.api();
        let limiter = self.limiter.clone();
        let url = format!("{}tags/ids", self.base_url);
        let ids = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            let response = Self::send(&limiter, || http.get(&url).query(&[("ids", &ids)])).await?;
            Self::json(response).await
        }))
    }

    fn search_tags(&self, tag_type: TagType, query: &str) -> TagListFuture {
        let http = self.network.api();
        let url = format!("{}tags/search", self.base_url);
        let limiter = self.limiter.clone();
        let body = serde_json::json!({"type":tag_type.as_str(),"query":query.trim().to_lowercase(),"limit":50});
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            let response = Self::send(&limiter, || http.post(&url).json(&body)).await?;
            let result: Vec<crate::api::Tag> = Self::json(response).await?;
            Ok(crate::api::Pagination {
                result,
                num_pages: Some(1),
                per_page: Some(50),
                total: None,
            })
        }))
    }

    fn tagged_galleries(
        &self,
        tag_id: u64,
        page: u32,
        per_page: Option<u32>,
        sort: Option<&str>,
    ) -> GalleryListFuture {
        let http = self.network.api();
        let base_url = self.base_url.clone();
        let limiter = Arc::clone(&self.limiter);
        let sort = sort.map(str::to_string);
        async_compat::Compat::new(Box::pin(async move {
            let http = http?;
            // `GET /galleries/tagged`: `tag_id` (числовой) + `page` + `per_page`
            // (до 100) + `sort` (этап 7b: из пресета фильтров). Публичный
            // read-эндпоинт: авторизация не нужна.
            let mut query = vec![
                ("tag_id".to_string(), tag_id.to_string()),
                ("page".to_string(), page.to_string()),
            ];
            if let Some(per_page) = per_page {
                query.push(("per_page".to_string(), per_page.to_string()));
            }
            if let Some(sort) = sort {
                query.push(("sort".to_string(), sort));
            }
            let url = format!("{}galleries/tagged", base_url);
            let response = Self::send(&limiter, move || http.get(&url).query(&query)).await?;
            Self::json(response).await
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Тестовый ключ: заведомо фиктивный (§11: реальных ключей в тестах нет).
    const TEST_KEY: &str = "test-key-not-real-0123456789";

    fn test_key() -> SecretString {
        SecretString::from(TEST_KEY.to_string())
    }

    /// Клиент, указывающий на mock-сервер wiremock.
    fn client_at(uri: &str) -> NhentaiClient {
        // `server.uri()` — без завершающего слэша; клиент добавляет путь сам.
        NhentaiClient::with_base_url(&format!("{uri}/"))
    }

    /// Нейтральная фикстура элемента списка (форма живого ответа, данные
    /// выдуманные — контента реального сервиса в тестах нет).
    fn fixture_item(id: u64) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "media_id": format!("000{id:06}"),
            "english_title": format!("Gallery {id} (fixture)"),
            "japanese_title": null,
            "thumbnail": format!("galleries/000{id:06}/thumb.webp"),
            "thumbnail_width": 250,
            "thumbnail_height": 356,
            "num_pages": 16,
            "num_favorites": 2,
            "tag_ids": [2937, 17249],
            "blacklisted": false
        })
    }

    #[tokio::test]
    async fn favorite_methods_share_account_state_with_paginated_list() {
        let server = MockServer::start().await;
        let auth = format!("Key {TEST_KEY}");
        let client = client_at(&server.uri());
        let key = test_key();
        for (request, set, expected) in [
            ("GET", None, false),
            ("POST", Some(true), true),
            ("DELETE", Some(false), false),
        ] {
            Mock::given(method(request))
                .and(path("/galleries/7/favorite"))
                .and(header("authorization", auth.as_str()))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(serde_json::json!({"favorited": expected})),
                )
                .expect(1)
                .mount(&server)
                .await;
            assert_eq!(
                client.favorite(&key, 7, set).await.unwrap().favorited,
                expected
            );
        }
        Mock::given(method("GET"))
            .and(path("/favorites"))
            .and(query_param("page", "2"))
            .and(header("authorization", auth.as_str()))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "result": [fixture_item(7)], "num_pages": 3, "per_page": 25, "total": 60
            })))
            .expect(1)
            .mount(&server)
            .await;
        let page = client.favorites(&key, 2).await.unwrap();
        assert_eq!(page.num_pages, Some(3));
        assert_eq!(page.result[0].id, 7);
    }

    #[tokio::test]
    async fn account_reads_comments_and_public_profiles() {
        let server = MockServer::start().await;
        let auth = format!("Key {TEST_KEY}");
        let poster = serde_json::json!({"id": 4, "username":"Tester", "slug":"tester", "avatar_url":"/avatar.png"});
        let mut public = poster.clone();
        public["about"] = serde_json::json!("Public about");
        for (route, body) in [("/user", poster.clone()), ("/users/4/tester", public)] {
            Mock::given(method("GET"))
                .and(path(route))
                .and(header("authorization", auth.as_str()))
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .expect(1)
                .mount(&server)
                .await;
        }
        Mock::given(method("GET"))
            .and(path("/galleries/9/comments"))
            .and(header("authorization", auth.as_str()))
            .and(query_param("page", "2"))
            .and(query_param("per_page", "20"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "result": [{"id": 1, "gallery_id": 9, "poster": poster, "body": "Comment", "post_date": 1700000000}],
                "num_pages": 3, "per_page": 20, "total": 47
            })))
            .expect(1).mount(&server).await;
        let client = client_at(&server.uri());
        let key = test_key();
        let comments = client.comments(&key, 9, 2).await.unwrap();
        assert_eq!(comments.num_pages, Some(3));
        let comment = &comments.result[0];
        assert_eq!(comment.body, "Comment");
        let me = client.profile(&key, None).await.unwrap();
        let author = client
            .profile(&key, Some((comment.poster.id, &comment.poster.slug)))
            .await
            .unwrap();
        assert_eq!(me.username, author.username);
        assert_eq!(author.about, "Public about");
    }

    #[tokio::test]
    async fn invalid_account_json_does_not_expose_response_values() {
        let server = MockServer::start().await;
        Mock::given(path("/user"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": TEST_KEY})),
            )
            .mount(&server)
            .await;
        let error = client_at(&server.uri())
            .profile(&test_key(), None)
            .await
            .unwrap_err();
        assert!(matches!(error, ApiError::BadResponse(_)));
        assert!(!format!("{error} {error:?}").contains(TEST_KEY));
    }

    #[tokio::test]
    async fn account_errors_do_not_return_the_servers_copy_of_the_key() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/favorites"))
            .respond_with(
                ResponseTemplate::new(401).set_body_json(serde_json::json!({"error": TEST_KEY})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let error = client_at(&server.uri())
            .favorites(&test_key(), 1)
            .await
            .unwrap_err();
        assert!(matches!(error, ApiError::Unauthorized(_)));
        assert!(!format!("{error} {error:?}").contains(TEST_KEY));
    }

    /// Успех: 200 OK на `GET /user` с заголовком `Authorization: Key <key>`.
    #[tokio::test]
    async fn validate_key_ok() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/v2/user"))
            .and(header("authorization", format!("Key {TEST_KEY}")))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"username": "tester"})),
            )
            .expect(1)
            .mount(&server)
            .await;

        let client = client_at(&format!("{}/api/v2", server.uri()));
        let result = client.validate_key(&test_key()).await;
        assert!(
            matches!(result, Ok(true)),
            "ожидался Ok(true), получено {result:?}"
        );
    }

    /// 401 → `Unauthorized` (неверный ключ).
    #[tokio::test]
    async fn validate_key_unauthorized() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(401)
                    .set_body_json(serde_json::json!({"error": "Invalid API key"})),
            )
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        match result {
            Err(ApiError::Unauthorized(message)) => {
                assert_eq!(message, "Invalid API key");
            }
            other => panic!("ожидался Unauthorized, получено {other:?}"),
        }
    }

    /// 403 → `Unauthorized` (ключ отозван/недостаточно прав).
    #[tokio::test]
    async fn validate_key_forbidden() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(403).set_body_json(serde_json::json!({"error": "Forbidden"})),
            )
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        assert!(
            matches!(result, Err(ApiError::Unauthorized(_))),
            "ожидался Unauthorized, получено {result:?}"
        );
    }

    /// 429 + `Retry-After: 30` → `RateLimited` с записанным retry_after (§2.1).
    /// Ожидание длиннее [`MAX_AUTO_RETRY_SECS`] — автоматического повтора нет,
    /// ошибка возвращается сразу (тест не должен спать 30 секунд).
    #[tokio::test]
    async fn validate_key_rate_limited_with_retry_after() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "30")
                    .set_body_json(serde_json::json!({"error": "Too Many Requests"})),
            )
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        match result {
            Err(ApiError::RateLimited { retry_after }) => {
                assert_eq!(retry_after, Some(30));
            }
            other => panic!("ожидался RateLimited, получено {other:?}"),
        }
    }

    /// 429 без `Retry-After` → `RateLimited` с `retry_after = None`.
    /// Без заголовка автоповтор невозможен (неизвестно, сколько ждать).
    #[tokio::test]
    async fn validate_key_rate_limited_without_retry_after() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        assert!(
            matches!(result, Err(ApiError::RateLimited { retry_after: None })),
            "ожидался RateLimited без retry_after, получено {result:?}"
        );
    }

    /// 429 + короткий `Retry-After` → клиент выжидает заголовок и повторяет
    /// запрос один раз; успех возвращается (§2.1: уважать `Retry-After`).
    ///
    /// Первый mock исчерпывается после одного срабатывания
    /// (`up_to_n_times(1)`), второй (200 OK) принимает повтор — порядок
    /// срабатывания в wiremock по регистрации.
    #[tokio::test]
    async fn rate_limited_auto_retries_once_and_succeeds() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "1")
                    .set_body_json(serde_json::json!({"error": "Too Many Requests"})),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"username": "tester"})),
            )
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        assert!(
            matches!(result, Ok(true)),
            "ожидался Ok(true) после автоповтора, получено {result:?}"
        );
    }

    #[tokio::test]
    async fn cooldown_applies_to_other_requests_without_truncating_retry_after() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "120"))
            .expect(1)
            .mount(&server)
            .await;
        let client = client_at(&server.uri());
        assert!(matches!(
            client.list_galleries(1, None).await,
            Err(ApiError::RateLimited {
                retry_after: Some(120)
            })
        ));
        assert!(matches!(
            client.search("test", 1, None).await,
            Err(ApiError::RateLimited {
                retry_after: Some(119..=120)
            })
        ));
        assert_eq!(client.requests_at_last_429(), Some(1));
    }

    #[tokio::test]
    async fn rate_limited_over_auto_retry_cap_is_not_retried() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "6")
                    .set_body_json(serde_json::json!({"error": "Too Many Requests"})),
            )
            .expect(1) // повтор не делается: сервера дёргают один раз
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        match result {
            Err(ApiError::RateLimited { retry_after }) => {
                assert_eq!(retry_after, Some(6));
            }
            other => panic!("ожидался RateLimited, получено {other:?}"),
        }
    }

    /// Таймаут соединения → `Network` (reqwest-ошибка оборачивается целиком).
    #[tokio::test]
    async fn validate_key_timeout_is_network_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(5)))
            .mount(&server)
            .await;

        let client = NhentaiClient::with_base_url_and_timeout(
            &format!("{}/", server.uri()),
            std::time::Duration::from_millis(200),
        );
        let result = client.validate_key(&test_key()).await;
        assert!(
            matches!(result, Err(ApiError::Network(_))),
            "ожидался Network (таймаут), получено {result:?}"
        );
    }

    /// Соединение отказано (порт закрыт) → `Network`; ключ не сохранять (§6).
    #[tokio::test]
    async fn validate_key_connection_refused() {
        // Порт 1 на loopback гарантированно закрыт → ECONNREFUSED.
        let client = NhentaiClient::with_base_url("http://127.0.0.1:1/");
        let result = client.validate_key(&test_key()).await;
        assert!(
            matches!(result, Err(ApiError::Network(_))),
            "ожидался Network, получено {result:?}"
        );
    }

    /// Битый JSON в теле ошибки 500 → `Http` с текстом тела (не паника).
    #[tokio::test]
    async fn validate_key_bad_json_error_body() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(ResponseTemplate::new(500).set_body_string("not-json{{{"))
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        match result {
            Err(ApiError::Http { status, message }) => {
                assert_eq!(status, 500);
                assert_eq!(message, "not-json{{{");
            }
            other => panic!("ожидался Http, получено {other:?}"),
        }
    }

    /// 400/422 → `BadResponse` (§2.1: bad request).
    #[tokio::test]
    async fn validate_key_bad_request() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user"))
            .respond_with(
                ResponseTemplate::new(422).set_body_json(
                    serde_json::json!({"error": "Validation error", "details": ["x"]}),
                ),
            )
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        assert!(
            matches!(result, Err(ApiError::BadResponse(_))),
            "ожидался BadResponse, получено {result:?}"
        );
    }

    /// Каталог: конверт `{result, num_pages, per_page, total}` (§2.2).
    #[tokio::test]
    async fn list_galleries_parses_envelope() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "result": [fixture_item(1), fixture_item(2)],
                "num_pages": 100,
                "per_page": 2,
                "total": 200
            })))
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).list_galleries(1, Some(2)).await;
        match result {
            Ok(page) => {
                assert_eq!(page.result.len(), 2);
                assert_eq!(page.result[0].display_title(), "Gallery 1 (fixture)");
                assert_eq!(page.num_pages, Some(100));
                assert_eq!(page.per_page, Some(2));
                assert_eq!(page.total, Some(200));
            }
            Err(err) => panic!("ожидался Ok, получено {err:?}"),
        }
    }

    /// Каталог: параметры `page` и `per_page` уходят в запрос (§2.2).
    #[tokio::test]
    async fn list_galleries_sends_query_params() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries"))
            .and(query_param("page", "3"))
            .and(query_param("per_page", "50"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"result": [], "num_pages": 10})),
            )
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).list_galleries(3, Some(50)).await;
        assert!(result.is_ok(), "ожидался Ok, получено {result:?}");
    }

    /// Поиск: `/search` с `query` и `page`; `per_page` не отправляется (§2.2).
    #[tokio::test]
    async fn search_sends_query_and_page() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .and(query_param("query", "language:japanese"))
            .and(query_param("page", "2"))
            .and(query_param("sort", "popular"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"result": [fixture_item(7)], "num_pages": 5}),
                ),
            )
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri())
            .search("language:japanese", 2, Some("popular"))
            .await;
        match result {
            Ok(page) => {
                assert_eq!(page.result.len(), 1);
                assert_eq!(page.result[0].id, 7);
            }
            Err(err) => panic!("ожидался Ok, получено {err:?}"),
        }
    }

    /// Поиск без сортировки: параметр `sort` не отправляется (этап 7b).
    #[tokio::test]
    async fn search_without_sort_omits_param() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .and(query_param("query", "fixtures"))
            .and(query_param("page", "1"))
            .and(wiremock::matchers::query_param_is_missing("sort"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"result": [fixture_item(7)], "num_pages": 1}),
                ),
            )
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).search("fixtures", 1, None).await;
        assert!(result.is_ok(), "ожидался Ok, получено {result:?}");
    }

    /// Список тегов: `GET /tags/{type}` с `page` и `per_page` (этап 7a).
    /// Форма ответа — как в записанном живом ответе nhentaipy
    /// (`public-017-GET-tags-type.json`): конверт + `Tag[]`.
    #[tokio::test]
    async fn list_tags_sends_type_page_and_parses_envelope() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/tags/artist"))
            .and(query_param("page", "2"))
            .and(query_param("per_page", "50"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "result": [
                    {"id": 49126, "type": "artist", "name": "Fixture",
                     "slug": "fixture", "count": 12}
                ],
                "num_pages": 3,
                "per_page": 50,
                "total": 121
            })))
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri())
            .list_tags(TagType::Artist, 2, Some(50))
            .await;
        match result {
            Ok(page) => {
                assert_eq!(page.result.len(), 1);
                assert_eq!(page.result[0].tag_type, "artist");
                assert_eq!(page.result[0].name, "Fixture");
                assert_eq!(page.num_pages, Some(3));
                assert_eq!(page.total, Some(121));
            }
            Err(err) => panic!("ожидался Ok, получено {err:?}"),
        }
    }

    #[tokio::test]
    async fn artist_search_uses_typed_post_and_bare_array() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/tags/search"))
            .and(wiremock::matchers::body_json(
                serde_json::json!({"query":"aki mori","type":"artist","limit":50}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                serde_json::json!([{"id":314,"type":"artist","name":"aki mori","count":17}]),
            ))
            .expect(1)
            .mount(&server)
            .await;
        let page = client_at(&server.uri())
            .search_tags(TagType::Artist, " Aki Mori ")
            .await
            .unwrap();
        assert_eq!(page.result[0].id, 314);
    }

    /// Список тегов: все типы из [`TagType::ALL`] дают корректный URL-путь.
    #[tokio::test]
    async fn card_tags_use_one_comma_separated_query() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/tags/ids"))
            .and(query_param("ids", "42,7"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {"id":7,"type":"artist","name":"A Mori"},{"id":42,"type":"group","name":"Studio"}
            ])))
            .expect(1)
            .mount(&server)
            .await;
        let tags = client_at(&server.uri())
            .tags_by_ids(&[42, 7])
            .await
            .unwrap();
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].name, "A Mori");
        assert!(tags[0].is_artist());
        assert!(!tags[1].is_artist());
    }

    #[tokio::test]
    async fn list_tags_covers_all_types() {
        let server = MockServer::start().await;
        for tag_type in TagType::ALL {
            Mock::given(method("GET"))
                .and(path(format!("/tags/{}", tag_type.as_str())))
                .and(query_param("page", "1"))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "result": [], "num_pages": 1, "per_page": 120, "total": 0
                })))
                .mount(&server)
                .await;
        }

        for tag_type in TagType::ALL {
            let result = client_at(&server.uri()).list_tags(tag_type, 1, None).await;
            assert!(
                result.is_ok(),
                "тип {} должен запрашивать /tags/{}: {result:?}",
                tag_type,
                tag_type
            );
        }
    }

    /// Галереи по тегу: `GET /galleries/tagged` с `tag_id`, `page`, `per_page`
    /// и `sort` (этап 7b). Форма — как в записанном живом ответе
    /// (`public-016-GET-galleries-tagged.json`): `total` может быть `null`.
    #[tokio::test]
    async fn tagged_galleries_sends_params_and_parses_envelope() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries/tagged"))
            .and(query_param("tag_id", "49126"))
            .and(query_param("page", "2"))
            .and(query_param("per_page", "25"))
            .and(query_param("sort", "date"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "result": [fixture_item(7)],
                "num_pages": 10,
                "per_page": 25,
                "total": null
            })))
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri())
            .tagged_galleries(49126, 2, Some(25), Some("date"))
            .await;
        match result {
            Ok(page) => {
                assert_eq!(page.result.len(), 1);
                assert_eq!(page.result[0].id, 7);
                assert_eq!(page.num_pages, Some(10));
                assert_eq!(page.total, None, "total: null должен допускаться");
            }
            Err(err) => panic!("ожидался Ok, получено {err:?}"),
        }
    }

    /// Детали: `GET /galleries/{id}` — полная карточка со страницами (§2.2).
    #[tokio::test]
    async fn gallery_parses_detail() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries/42"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": 42,
                "media_id": "000042",
                "title": {"english": "Fixture", "japanese": null, "pretty": "Fixture"},
                "cover": {"path": "galleries/000042/cover.jpg", "width": 350, "height": 518},
                "thumbnail": {"path": "galleries/000042/thumb.jpg", "width": 250, "height": 370},
                "scanlator": "",
                "upload_date": 1653241615,
                "tags": [
                    {"id": 2937, "type": "tag", "name": "fixture", "slug": "fixture",
                     "url": "/tag/fixture/", "count": 1}
                ],
                "num_pages": 2,
                "num_favorites": 5,
                "pages": [
                    {"number": 1, "path": "galleries/000042/1.jpg", "width": 1280, "height": 1893},
                    {"number": 2, "path": "galleries/000042/2.jpg", "width": 1280, "height": 1893}
                ]
            })))
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).gallery(42).await;
        match result {
            Ok(gallery) => {
                assert_eq!(gallery.id, 42);
                assert_eq!(gallery.display_title(), "Fixture");
                assert_eq!(gallery.tags[0].tag_type, "tag");
                assert_eq!(gallery.pages.len(), 2);
                assert_eq!(gallery.pages[1].number, 2);
            }
            Err(err) => panic!("ожидался Ok, получено {err:?}"),
        }
    }

    /// Детали: 404 → `Http` (галерея не найдена).
    #[tokio::test]
    async fn gallery_not_found() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries/999999"))
            .respond_with(
                ResponseTemplate::new(404).set_body_json(serde_json::json!({"error": "Not found"})),
            )
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).gallery(999999).await;
        match result {
            Err(ApiError::Http { status, .. }) => assert_eq!(status, 404),
            other => panic!("ожидался Http 404, получено {other:?}"),
        }
    }

    #[tokio::test]
    async fn oversized_json_is_rejected_but_error_status_and_retry_are_preserved() {
        let server = MockServer::start().await;
        Mock::given(path("/galleries/popular"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(format!("[]{}", " ".repeat(MAX_JSON_BYTES))),
            )
            .mount(&server)
            .await;
        Mock::given(path("/user"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("Retry-After", "20")
                    .set_body_string(" ".repeat(MAX_ERROR_BYTES + 1)),
            )
            .mount(&server)
            .await;
        let client = client_at(&server.uri());
        assert!(matches!(
            client.popular().await,
            Err(ApiError::BadResponse(_))
        ));
        assert!(matches!(
            client.validate_key(&test_key()).await,
            Err(ApiError::RateLimited {
                retry_after: Some(20)
            })
        ));
    }

    /// Детали: 200 с битым JSON → `BadResponse` (не паника).
    #[tokio::test]
    async fn gallery_bad_json() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries/42"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not-json{{{"))
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).gallery(42).await;
        assert!(
            matches!(result, Err(ApiError::BadResponse(_))),
            "ожидался BadResponse, получено {result:?}"
        );
    }

    /// Популярное: «голый» массив (форма записанного живого ответа) →
    /// [`Pagination`] без метаданных конверта (§2.2).
    #[tokio::test]
    async fn popular_parses_bare_array() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries/popular"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!([fixture_item(1), fixture_item(2)])),
            )
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).popular().await;
        match result {
            Ok(page) => {
                assert_eq!(page.result.len(), 2);
                assert_eq!(page.num_pages, None);
                assert_eq!(page.total, None);
            }
            Err(err) => panic!("ожидался Ok, получено {err:?}"),
        }
    }

    /// Случайная галерея: `{"id": N}`.
    #[tokio::test]
    async fn random_parses_id() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries/random"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": 123})))
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).random().await;
        match result {
            Ok(random) => assert_eq!(random.id, 123),
            Err(err) => panic!("ожидался Ok, получено {err:?}"),
        }
    }

    /// 429 + `Retry-After` на поисковом эндпоинте → `RateLimited` (§2.1).
    #[tokio::test]
    async fn search_rate_limited_with_retry_after() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/search"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("retry-after", "10")
                    .set_body_json(serde_json::json!({"error": "Too Many Requests"})),
            )
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).search("fixture", 1, None).await;
        match result {
            Err(ApiError::RateLimited { retry_after }) => {
                assert_eq!(retry_after, Some(10));
            }
            other => panic!("ожидался RateLimited, получено {other:?}"),
        }
    }

    /// Token bucket: при пустом бакете третий запрос отклоняется локально —
    /// до сервера доходят только первые два (§2.1: не создавать нагрузку).
    #[tokio::test]
    async fn rate_limit_rejects_when_bucket_empty() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/galleries/random"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": 1})))
            .expect(2) // третий запрос не должен дойти до сервера
            .mount(&server)
            .await;

        let client = NhentaiClient::with_rate_limit(&format!("{}/", server.uri()), 2.0, 60.0);
        assert!(client.random().await.is_ok(), "первый запрос должен пройти");
        assert!(client.random().await.is_ok(), "второй запрос должен пройти");
        match client.random().await {
            Err(ApiError::RateLimited { retry_after }) => {
                assert!(
                    retry_after.is_some(),
                    "локальный отказ должен нести retry_after"
                );
            }
            other => panic!("ожидался RateLimited, получено {other:?}"),
        }
    }
}
