//! Тестовая реализация [`MangaApi`] на тестовых данных (§5 `AGENTS.md`).
//!
//! Используется на этапах 2–3, пока реальный клиент не подключён к живому
//! API. Все данные — нейтральные заглушки: никакого контента реального
//! сервиса (README, раздел 16).

use std::sync::{Arc, Mutex};

use secrecy::{ExposeSecret, SecretString};

use super::error::ApiError;
use super::{Gallery, MangaApi, Page};

/// Ключ, который принимает mock (тестовый, не настоящий).
pub const MOCK_API_KEY: &str = "mock-api-key";

/// Бэкенд, к которому относится mock-клиент.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MockBackend {
    /// Системное хранилище (keyring).
    Keyring,
    /// Файл с парольной фразой (только Linux).
    PassphraseFile,
    /// Ключ только в памяти.
    Session,
}

/// Mock-клиент API с настраиваемым поведением проверки ключа.
pub struct MockMangaApi {
    /// Какой бэкенд хранит ключ (влияет на сообщения об ошибках хранилища).
    backend: MockBackend,
    /// Сохранённые ключи (для проверки «ключ найден после сохранения»).
    saved_keys: Mutex<Vec<String>>,
}

impl MockMangaApi {
    /// Создаёт mock для указанного бэкенда.
    pub fn new(backend: MockBackend) -> Self {
        Self {
            backend,
            saved_keys: Mutex::new(Vec::new()),
        }
    }

    /// Бэкенд mock-клиента.
    pub fn backend(&self) -> MockBackend {
        self.backend
    }

    /// Сколько ключей сохранено (для тестов).
    pub fn saved_keys_count(&self) -> usize {
        self.saved_keys.lock().expect("saved_keys poisoned").len()
    }

    /// Ключ был сохранён (тест «ключ не теряется»).
    pub fn has_saved_key(&self) -> bool {
        self.saved_keys_count() > 0
    }

    /// Сохраняет ключ во «внутреннее хранилище» mock-клиента.
    pub fn save_key(&self, key: &SecretString) {
        self.saved_keys
            .lock()
            .expect("saved_keys poisoned")
            .push(key.expose_secret().to_string());
    }
}

impl MangaApi for MockMangaApi {
    fn validate_key(&self, key: &SecretString) -> super::ValidateKeyFuture {
        let key = key.clone();
        async_compat::Compat::new(Box::pin(async move {
            if key.expose_secret() == MOCK_API_KEY {
                Ok(true)
            } else {
                Ok(false)
            }
        }))
    }
}

/// Синхронная проверка ключа (тесты UI-логики без GPUI-исполнителя).
pub fn validate_key_sync(_api: &MockMangaApi, key: &SecretString) -> Result<bool, ApiError> {
    if key.expose_secret() == MOCK_API_KEY {
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Моки галерей для экранов Library/Details (этап 3): 30 нейтральных записей
/// (пагинация по 25 — как в реальном API: две страницы). Контента реального
/// сервиса нет (раздел 16 `AGENTS.md`).
pub fn mock_galleries() -> Vec<Gallery> {
    (1..=30)
        .map(|id| Gallery {
            id,
            title: format!("Gallery {id} (mock)"),
            media_id: format!("000{id:06}"),
            num_pages: 2,
            pages: vec![
                Page {
                    t: "j".into(),
                    w: 800,
                    h: 1200,
                },
                Page {
                    t: "p".into(),
                    w: 800,
                    h: 1200,
                },
            ],
        })
        .collect()
}

/// Convenience-создание mock-клиента в `Arc` (для UI-кода).
#[allow(dead_code)]
pub fn arc_mock(backend: MockBackend) -> Arc<MockMangaApi> {
    Arc::new(MockMangaApi::new(backend))
}
