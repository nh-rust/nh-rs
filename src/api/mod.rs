//! Модуль API-слоя: трейт [`MangaApi`], клиент nhentai, модели, ошибки.
//!
//! Весь код взаимодействия с сервисом спрятан за трейтом `MangaApi` (§5
//! `AGENTS.md`): UI зависит от трейта, а не от reqwest. Это нужно для моков,
//! тестов и смены сервиса.

pub mod client;
pub mod error;
pub mod mock;
pub mod models;

pub use error::ApiError;
pub use models::{Gallery, Page};

use secrecy::SecretString;

/// Фьючерс проверки ключа для исполнителя GPUI (§7 `AGENTS.md`).
///
/// `async_compat::Compat` позволяет запускать reqwest-фьючерсы на
/// foreground-исполнителе GPUI без tokio.
pub type ValidateKeyFuture = async_compat::Compat<
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool, ApiError>> + Send>>,
>;

/// Трейт доступа к API манги (§5 `AGENTS.md`).
///
/// Реализации: [`client::NhentaiClient`] (реальный сервис) и
/// [`mock::MockMangaApi`] (тестовые данные, этапы 2–3).
pub trait MangaApi: Send + Sync {
    /// Проверяет ключ: `GET /user/profile` с `Authorization: Key <key>`.
    ///
    /// Возвращает [`ValidateKeyFuture`] для запуска на исполнителе
    /// GPUI (раздел 7 `AGENTS.md`). `Ok(true)` — ключ валиден; `Ok(false)` —
    /// 401/403 (неверный ключ); сетевые ошибки — [`ApiError::Network`],
    /// 429 — [`ApiError::RateLimited`].
    fn validate_key(&self, key: &SecretString) -> ValidateKeyFuture;
}

/// Обёртка над ключом для построения заголовка авторизации.
///
/// Ключ не логируется: единственное место, где он раскрывается, —
/// [`auth_header_value`](Self::auth_header_value) (§6 `AGENTS.md`).
/// `Debug` безопасен: [`SecretString`] печатается как `[REDACTED]`.
#[derive(Clone, Debug)]
#[allow(dead_code)] // Этап 4: используется реальным клиентом.
pub struct AuthenticatedClient {
    key: SecretString,
}

#[allow(dead_code)] // Этап 4: используется реальным клиентом.
impl AuthenticatedClient {
    /// Создаёт обёртку над ключом.
    pub fn new(key: SecretString) -> Self {
        Self { key }
    }

    /// Значение ключа (вызывать только при построении запроса).
    pub fn key(&self) -> &SecretString {
        &self.key
    }

    /// Значение заголовка `Authorization` (§2.1: `Key <key>`).
    pub fn auth_header_value(&self) -> String {
        use secrecy::ExposeSecret;
        format!("Key {}", self.key.expose_secret())
    }
}

#[cfg(test)]
mod tests {
    use super::models::{Gallery, GalleryList, Page, Profile};
    use super::*;
    use secrecy::SecretString;

    /// Заведомо фиктивный ключ для проверки утечек (§11).
    const FAKE_KEY: &str = "leak-test-key-DO-NOT-PRINT-9f3a7c";

    fn fake_key() -> SecretString {
        SecretString::from(FAKE_KEY.to_string())
    }

    /// Значение ключа не должно появляться в `Debug`/`Display` моделей (§11).
    #[test]
    fn key_not_in_model_debug() {
        let rendered = format!(
            "{:?} {:?} {:?} {:?}",
            Profile {
                username: "tester".into()
            },
            Gallery {
                id: 1,
                title: "t".into(),
                media_id: "000001".into(),
                num_pages: 2,
                pages: vec![Page {
                    t: "j".into(),
                    w: 800,
                    h: 1200
                }],
            },
            GalleryList {
                galleries: vec![],
                page: 1,
                pages: 1,
            },
            Page {
                t: "p".into(),
                w: 1,
                h: 1
            },
        );
        assert!(
            !rendered.contains(FAKE_KEY),
            "ключ просочился в Debug моделей: {rendered}"
        );
    }

    /// Значение ключа не должно появляться в `Debug`/`Display` ошибок API (§11).
    #[test]
    fn key_not_in_api_error_debug() {
        let errors = [
            ApiError::Unauthorized("invalid".into()),
            ApiError::RateLimited {
                retry_after: Some(30),
            },
            ApiError::BadResponse("bad".into()),
            ApiError::Http {
                status: 500,
                message: "boom".into(),
            },
        ];
        for error in errors {
            let debug = format!("{error:?}");
            let display = format!("{error}");
            assert!(
                !debug.contains(FAKE_KEY) && !display.contains(FAKE_KEY),
                "ключ просочился в ошибку API: {debug} / {display}"
            );
        }
    }

    /// `SecretString` печатается как `[REDACTED]`: ключ не утекает (§6).
    /// `Display` у типа нет — раскрыть значение через форматирование нельзя.
    #[test]
    fn secret_string_debug_is_redacted() {
        let secret = fake_key();
        let debug = format!("{secret:?}");
        assert!(
            !debug.contains(FAKE_KEY),
            "ключ просочился в Debug SecretString: {debug}"
        );
    }

    /// `AuthenticatedClient` не утекает ключ через `Debug`, но корректно
    /// строит заголовок — единственное легальное место раскрытия (§6).
    #[test]
    fn authenticated_client_debug_is_safe_header_is_correct() {
        let client = AuthenticatedClient::new(fake_key());
        let debug = format!("{client:?}");
        assert!(
            !debug.contains(FAKE_KEY),
            "ключ просочился в Debug AuthenticatedClient: {debug}"
        );
        assert_eq!(client.auth_header_value(), format!("Key {FAKE_KEY}"));
    }
}
