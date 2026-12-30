//! Модуль API-слоя: трейт [`MangaApi`], клиент nhentai, модели, ошибки.
//!
//! Весь код взаимодействия с сервисом спрятан за трейтом `MangaApi` (§5
//! `AGENTS.md`): UI зависит от трейта, а не от reqwest. Это нужно для моков,
//! тестов и смены сервиса.
//!
//! Все методы возвращают фьючерсы в [`async_compat::Compat`] — их можно
//! запускать на исполнителе GPUI без tokio (раздел 7 `AGENTS.md`).

pub mod client;
pub mod error;
pub mod mock;
pub mod models;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use secrecy::SecretString;

pub use error::ApiError;
pub use models::{Gallery, GalleryListItem, Pagination, Tag, TagType};

/// Фьючерс проверки ключа для исполнителя GPUI (§7 `AGENTS.md`).
pub type ValidateKeyFuture =
    async_compat::Compat<Pin<Box<dyn Future<Output = Result<bool, ApiError>> + Send>>>;

/// Фьючерс списочного эндпоинта (каталог / поиск / популярные / по тегу).
pub type GalleryListFuture = async_compat::Compat<
    Pin<Box<dyn Future<Output = Result<Pagination<GalleryListItem>, ApiError>> + Send>>,
>;

/// Фьючерс деталей галереи.
pub type GalleryFuture =
    async_compat::Compat<Pin<Box<dyn Future<Output = Result<Gallery, ApiError>> + Send>>>;

/// Фьючерс случайной галереи.
#[cfg(test)]
pub type RandomGalleryFuture = async_compat::Compat<
    Pin<Box<dyn Future<Output = Result<models::RandomGallery, ApiError>> + Send>>,
>;

/// Список тегов без пагинации, полученный по идентификаторам.
pub type TagsByIdFuture =
    async_compat::Compat<Pin<Box<dyn Future<Output = Result<Vec<Tag>, ApiError>> + Send>>>;

/// Фьючерс списка тегов (`GET /tags/{type}`, этап 7a).
pub type TagListFuture =
    async_compat::Compat<Pin<Box<dyn Future<Output = Result<Pagination<Tag>, ApiError>> + Send>>>;

/// Общий handle API для UI: `Arc<dyn MangaApi>` (реальный клиент или мок).
pub type ApiHandle = Arc<dyn MangaApi>;

/// Результат операции аккаунта на исполнителе GPUI.
pub(crate) type AccountFuture<T> =
    async_compat::Compat<Pin<Box<dyn Future<Output = Result<T, ApiError>> + Send>>>;

/// Трейт доступа к API манги (§5 `AGENTS.md`).
///
/// Реализации: [`client::NhentaiClient`] (реальный сервис, этап 4) и
/// [`mock::MockMangaApi`] (тестовые данные). UI зависит только от трейта.
pub trait MangaApi: Send + Sync {
    /// Число запросов за 60 секунд до последнего серверного 429 включительно.
    fn requests_at_last_429(&self) -> Option<usize> {
        None
    }

    /// Возвращает страницу избранного аккаунта.
    fn favorites(&self, key: &SecretString, page: u32) -> GalleryListFuture;

    /// Читает состояние (None) или устанавливает его (Some).
    fn favorite(
        &self,
        key: &SecretString,
        id: u64,
        set: Option<bool>,
    ) -> AccountFuture<models::Favorite>;

    /// Возвращает страницу комментариев к работе.
    fn comments(
        &self,
        key: &SecretString,
        id: u64,
        page: u32,
    ) -> AccountFuture<Pagination<models::Comment>>;

    /// Читает публичные поля своего профиля или профиля автора комментария.
    fn profile(
        &self,
        key: &SecretString,
        user: Option<(u64, &str)>,
    ) -> AccountFuture<models::PublicProfile>;
    /// Проверяет ключ: `GET /user` с `Authorization: Key <key>`.
    ///
    /// `Ok(true)` — ключ принят, `Ok(false)` — ключ не принят в мок-режиме.
    /// Реальный клиент возвращает [`ApiError::Unauthorized`] при 401/403,
    /// [`ApiError::Network`] при сетевой ошибке и [`ApiError::RateLimited`] при 429.
    fn validate_key(&self, key: &SecretString) -> ValidateKeyFuture;

    /// Каталог галерей: `GET /galleries` с `page` (1-based) и `per_page`.
    ///
    /// `per_page` — до 100 (§2.2); `None` — серверное значение по умолчанию.
    fn list_galleries(&self, page: u32, per_page: Option<u32>) -> GalleryListFuture;

    /// Поиск: `GET /search` с `query`, `page` (1-based) и `sort` (этап 7b).
    ///
    /// Эндпоинт всегда отдаёт 25 элементов на страницу — `per_page`
    /// игнорируется (§2.2). Синтаксис запроса: ключевые слова, `tag:"..."`,
    /// `language:...`, `-tag` для исключения. `sort` — параметр запроса
    /// (словарь сервиса, например `popular`, `date`; `None` — не передаётся).
    fn search(&self, query: &str, page: u32, sort: Option<&str>) -> GalleryListFuture;

    /// Поиск с ключом для проверки подписок. Мок использует те же данные.
    fn search_with_key(
        &self,
        _key: &SecretString,
        query: &str,
        page: u32,
        sort: Option<&str>,
    ) -> GalleryListFuture {
        self.search(query, page, sort)
    }

    /// Детали галереи: `GET /galleries/{id}` (включает `pages`).
    fn gallery(&self, id: u64) -> GalleryFuture;

    /// Популярные галереи: `GET /galleries/popular`.
    fn popular(&self) -> GalleryListFuture;

    /// Проверка контракта `GET /galleries/random` (только ID).
    #[cfg(test)]
    fn random(&self) -> RandomGalleryFuture;

    /// Список тегов типа: `GET /tags/{type}` с `page` (1-based) и `per_page`.
    ///
    /// Серверное значение `per_page` по умолчанию — 120 (этап 7a).
    /// Ответ — конверт `{result: Tag[], num_pages, per_page, total}`.
    fn list_tags(&self, tag_type: TagType, page: u32, per_page: Option<u32>) -> TagListFuture;

    /// Поиск по началу имени во всём справочнике: `POST /tags/search`.
    fn search_tags(&self, tag_type: TagType, query: &str) -> TagListFuture;

    /// Имена и типы тегов карточек каталога (до 100 ID за запрос).
    fn tags_by_ids(&self, ids: &[u64]) -> TagsByIdFuture;

    /// Галереи с тегом: `GET /galleries/tagged` с `tag_id`, `page`, `per_page`
    /// и `sort` (этап 7b: сортировка из пресета фильтров).
    ///
    /// `per_page` — до 100; `None` — серверное значение по умолчанию.
    /// В записанных живых ответах `total` может быть `null` — [`Pagination`]
    /// это допускает.
    fn tagged_galleries(
        &self,
        tag_id: u64,
        page: u32,
        per_page: Option<u32>,
        sort: Option<&str>,
    ) -> GalleryListFuture;
}

/// Обёртка над ключом для построения заголовка авторизации.
///
/// Ключ не логируется: единственное место, где он раскрывается, —
/// [`auth_header_value`](Self::auth_header_value) (§6 `AGENTS.md`).
/// `Debug` безопасен: [`SecretString`] печатается как `[REDACTED]`.
#[derive(Clone, Debug)]
pub struct AuthenticatedClient {
    key: SecretString,
}

impl AuthenticatedClient {
    /// Создаёт обёртку над ключом.
    pub fn new(key: SecretString) -> Self {
        Self { key }
    }

    /// Значение заголовка `Authorization` (§2.1: `Key <key>`).
    pub fn auth_header_value(&self) -> String {
        use secrecy::ExposeSecret;
        format!("Key {}", self.key.expose_secret())
    }
}

#[cfg(test)]
mod tests {
    use super::models::{
        Gallery, GalleryListItem, GalleryTitle, PageInfo, Pagination, PublicProfile,
    };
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
            PublicProfile {
                id: 1,
                username: "tester".into(),
                slug: "tester".into(),
                avatar_url: String::new(),
                about: String::new(),
                favorite_tags: String::new(),
            },
            Gallery {
                id: 1,
                media_id: "000001".into(),
                title: GalleryTitle::default(),
                cover: None,
                thumbnail: None,
                scanlator: String::new(),
                upload_date: None,
                tags: vec![],
                num_pages: 2,
                num_favorites: 0,
                pages: vec![PageInfo {
                    number: 1,
                    path: "galleries/000001/1.jpg".into(),
                    width: 800,
                    height: 1200,
                    thumbnail: None,
                    thumbnail_width: None,
                    thumbnail_height: None,
                }],
            },
            Pagination {
                result: vec![GalleryListItem {
                    id: 1,
                    media_id: "000001".into(),
                    english_title: Some("t".into()),
                    japanese_title: None,
                    thumbnail: None,
                    thumbnail_width: None,
                    thumbnail_height: None,
                    num_pages: 2,
                    num_favorites: 0,
                    tag_ids: vec![],
                    blacklisted: false,
                }],
                num_pages: Some(1),
                per_page: Some(25),
                total: Some(1),
            },
            GalleryListItem {
                id: 1,
                media_id: "000001".into(),
                english_title: None,
                japanese_title: None,
                thumbnail: None,
                thumbnail_width: None,
                thumbnail_height: None,
                num_pages: 0,
                num_favorites: 0,
                tag_ids: vec![],
                blacklisted: false,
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
            // Человекочитаемое сообщение для UI не раскрывает деталей (§6).
            let user_message = error.user_message();
            assert!(
                !user_message.contains(FAKE_KEY),
                "ключ просочился в сообщение для пользователя: {user_message}"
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
