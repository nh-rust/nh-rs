//! Ошибки API-слоя (§2.1 `AGENTS.md`).

use crate::ui::i18n::{tr, tr_format};

/// Ошибка обращения к API.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// Сетевая ошибка: соединение, DNS, таймаут. Ключ не сохранять (§6).
    #[error("сеть недоступна: {0}")]
    Network(#[source] reqwest::Error),
    /// Активное подключение требует настройки.
    #[error("{0}")]
    Connection(#[from] crate::network::ConnectionError),
    /// Прокси требует действительные учётные данные.
    #[error("proxy authentication required")]
    ProxyAuth,
    /// Сервер вернул 401/403: ключ неверен или отсутствует.
    #[error("неверный ключ: {0}")]
    Unauthorized(String),
    /// Превышен лимит запросов (429). `retry_after` — из заголовка, если есть.
    #[error("превышен лимит запросов (429), повторите позже")]
    RateLimited {
        /// Задержка из заголовка `Retry-After`, если сервис её вернул.
        retry_after: Option<u64>,
    },
    /// Неожиданный формат ответа (битый JSON, неожиданная структура).
    #[error("неожиданный формат ответа: {0}")]
    BadResponse(String),
    /// Прочая HTTP-ошибка (4xx/5xx).
    #[error("HTTP-ошибка {status}: {message}")]
    Http {
        /// HTTP-статус ответа.
        status: u16,
        /// Сообщение из тела ошибки (поле `error`), если есть.
        message: String,
    },
}

impl ApiError {
    /// Не доверяем тексту ошибки авторизованного API: сервер может вернуть заголовок целиком.
    pub(super) fn redact_server_details(self) -> Self {
        let redacted = || tr("подробности скрыты");
        match self {
            Self::Unauthorized(_) => Self::Unauthorized(redacted()),
            Self::Http { status, .. } => Self::Http {
                status,
                message: redacted(),
            },
            Self::BadResponse(_) => Self::BadResponse(redacted()),
            error => error,
        }
    }

    /// Классифицирует HTTP-ответ по статусу (§2.1).
    pub fn from_response(status: reqwest::StatusCode, body: &str) -> Self {
        match status.as_u16() {
            400 | 422 => Self::BadResponse(extract_error_message(body)),
            401 | 403 => Self::Unauthorized(extract_error_message(body)),
            429 => Self::RateLimited { retry_after: None },
            other => Self::Http {
                status: other,
                message: extract_error_message(body),
            },
        }
    }

    /// Записывает `Retry-After` в ошибку 429, если он пришёл от сервиса.
    pub fn with_retry_after(self, retry_after: Option<u64>) -> Self {
        match self {
            Self::RateLimited { .. } => Self::RateLimited { retry_after },
            other => other,
        }
    }

    /// Человекочитаемое сообщение для UI (§6 `AGENTS.md`).
    ///
    /// Технические детали (тело ответа, заголовки) не раскрываются: сырой
    /// текст ошибки сервиса и любые секреты в сообщение не попадают.
    pub fn user_message(&self) -> String {
        match self {
            Self::Network(_) => tr("Сеть недоступна. Проверьте подключение и повторите попытку."),
            Self::Connection(_) => tr("Проверьте параметры в разделе «Подключение»."),
            Self::ProxyAuth => tr("Прокси не принял учётные данные."),
            Self::Unauthorized(_) => tr("Неверный ключ или недостаточно прав."),
            Self::RateLimited { retry_after } => match retry_after {
                Some(secs) => tr_format!(
                    "Превышен лимит запросов. Повторите через {secs} с.",
                    "Rate limit reached. Retry in {secs} s."
                ),
                None => tr("Превышен лимит запросов. Повторите позже."),
            },
            Self::BadResponse(_) => tr("Неожиданный формат ответа сервиса."),
            Self::Http { status, .. } => tr_format!(
                "Ошибка сервиса (HTTP {status}).",
                "Service error (HTTP {status})."
            ),
        }
    }
}

/// Извлекает сообщение ошибки из тела `{"error": "...", "details": [...]}` (§2.1).
fn extract_error_message(body: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(body) {
        Ok(value) => value
            .get("error")
            .and_then(|error| error.as_str())
            .unwrap_or(body)
            .chars()
            .take(200)
            .collect(),
        Err(_) => body.chars().take(200).collect(),
    }
}
