//! Ошибки API-слоя (§2.1 `AGENTS.md`).

/// Ошибка обращения к API.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// Сетевая ошибка: соединение, DNS, таймаут. Ключ не сохранять (§6).
    #[error("сеть недоступна: {0}")]
    Network(#[source] reqwest::Error),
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
