//! Клиент nhentai API v2 (§2 `AGENTS.md`).
//!
//! HTTP — `reqwest` с `rustls-tls`. Заголовки авторизации помечаются
//! `set_sensitive(true)`; ключ не логируется (§6).
//!
//! Базовый URL задаётся через `NH_RS_API_BASE_URL` (по умолчанию —
//! `https://nhentai.net/api/v2/`); это позволяет тестам и dev-сборкам
//! работать против локального mock-сервера без изменения кода.
//!
//! reqwest-фьючерсы оборачиваются в [`async_compat::Compat`], чтобы их можно
//! было запускать на исполнителе GPUI (раздел 7 `AGENTS.md`).
#![allow(dead_code)] // Этап 4: клиент подключается к живому API.

use secrecy::SecretString;

use super::error::ApiError;
use super::{AuthenticatedClient, MangaApi};

/// Базовый URL API по умолчанию (§2.1).
pub const DEFAULT_BASE_URL: &str = "https://nhentai.net/api/v2/";

/// Реальный клиент nhentai API.
pub struct NhentaiClient {
    http: reqwest::Client,
    base_url: String,
}

impl NhentaiClient {
    /// Создаёт клиент с базовым URL из `NH_RS_API_BASE_URL` или дефолтным.
    pub fn new() -> Self {
        let base_url =
            std::env::var("NH_RS_API_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
        Self::with_base_url(&base_url)
    }

    /// Создаёт клиент с указанным базовым URL (тесты, dev-сборки).
    pub fn with_base_url(base_url: &str) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: base_url.to_string(),
        }
    }

    /// Создаёт клиент с базовым URL и таймаутом запросов (тесты, §11).
    pub fn with_base_url_and_timeout(base_url: &str, timeout: std::time::Duration) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(timeout)
                .build()
                .expect("не удалось построить HTTP-клиент"),
            base_url: base_url.to_string(),
        }
    }

    /// Проверяет ключ: `GET /user/profile` (§2.1).
    ///
    /// `Ok(true)` — 200 OK; `Ok(false)` — 401/403; остальное — [`ApiError`].
    /// При 429 учитывает заголовок `Retry-After` (§2.1).
    async fn validate_key_owned(
        http: reqwest::Client,
        base_url: String,
        key: SecretString,
    ) -> Result<bool, ApiError> {
        let url = format!("{}user/profile", base_url);
        // Ключ раскрывается только здесь — в момент построения заголовка (§6).
        // `HeaderValue::set_sensitive(true)` — значение не попадёт в логи
        // reqwest/http (§6 «Запреты»).
        let mut header =
            http::HeaderValue::from_str(&AuthenticatedClient::new(key).auth_header_value())
                .map_err(|err| ApiError::BadResponse(err.to_string()))?;
        header.set_sensitive(true);

        let response = http
            .get(&url)
            .header("Authorization", header)
            .send()
            .await
            .map_err(ApiError::Network)?;
        let status = response.status();
        if status.is_success() {
            // Тело профиля на этапе 2 не разбираем: важен только факт 200.
            return Ok(true);
        }

        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok());
        let body = response.text().await.unwrap_or_default();
        Err(ApiError::from_response(status, &body).with_retry_after(retry_after))
    }
}

impl Default for NhentaiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl MangaApi for NhentaiClient {
    fn validate_key(&self, key: &SecretString) -> super::ValidateKeyFuture {
        // Копируем данные во фьючерс, чтобы он был 'static (trait-объект
        // `dyn Future + Send` требует 'static по умолчанию).
        let http = self.http.clone();
        let base_url = self.base_url.clone();
        let key = key.clone();
        async_compat::Compat::new(Box::pin(async move {
            Self::validate_key_owned(http, base_url, key).await
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path};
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

    /// Успех: 200 OK на `GET /user/profile` с заголовком `Authorization: Key <key>`.
    #[tokio::test]
    async fn validate_key_ok() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user/profile"))
            .and(header("authorization", format!("Key {TEST_KEY}")))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"username": "tester"})),
            )
            .expect(1)
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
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
            .and(path("/user/profile"))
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
            .and(path("/user/profile"))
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
    #[tokio::test]
    async fn validate_key_rate_limited_with_retry_after() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user/profile"))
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
    #[tokio::test]
    async fn validate_key_rate_limited_without_retry_after() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user/profile"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        let result = client_at(&server.uri()).validate_key(&test_key()).await;
        assert!(
            matches!(result, Err(ApiError::RateLimited { retry_after: None })),
            "ожидался RateLimited без retry_after, получено {result:?}"
        );
    }

    /// Таймаут соединения → `Network` (reqwest-ошибка оборачивается целиком).
    #[tokio::test]
    async fn validate_key_timeout_is_network_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user/profile"))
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
            .and(path("/user/profile"))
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
            .and(path("/user/profile"))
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
}
