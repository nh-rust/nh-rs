//! Тестовая реализация [`MangaApi`] на тестовых данных (§5 `AGENTS.md`).
//!
//! Используется в тестах и при `NH_RS_MOCK_API=1` (разработка UI без сети).
//! Все данные — нейтральные заглушки: никакого контента реального сервиса
//! (README, раздел 16).

use std::sync::{Arc, Mutex};

use secrecy::{ExposeSecret, SecretString};

use super::error::ApiError;
use super::models::{
    Gallery, GalleryListItem, GalleryTitle, ImageInfo, PageInfo, Pagination, RandomGallery, Tag,
};
use super::{GalleryFuture, GalleryListFuture, MangaApi, RandomGalleryFuture, ValidateKeyFuture};

/// Ключ, который принимает mock (тестовый, не настоящий).
pub const MOCK_API_KEY: &str = "mock-api-key";

/// Число мок-галерей (пагинация по 25 — как в реальном API: две страницы).
pub const MOCK_GALLERY_COUNT: u64 = 30;

/// Mock-клиент API с настраиваемым поведением проверки ключа.
#[derive(Default)]
pub struct MockMangaApi {
    /// Сохранённые ключи (для проверки «ключ найден после сохранения»).
    saved_keys: Mutex<Vec<String>>,
    /// Счётчик `random()`: детерминированное циклическое ID (тесты).
    random_ix: Arc<Mutex<u64>>,
    /// Инъекция «ключ не принят»: контент-эндпоинты возвращают
    /// [`ApiError::Unauthorized`] — ленивая валидация ключа (этап 6, §6).
    unauthorized: Arc<Mutex<bool>>,
}

impl MockMangaApi {
    /// Создаёт mock.
    pub fn new() -> Self {
        Self::default()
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

    /// Включает/выключает инъекцию «ключ не принят сервисом» (401/403):
    /// контент-эндпоинты ([`MangaApi::list_galleries`], [`MangaApi::search`],
    /// [`MangaApi::gallery`]) возвращают [`ApiError::Unauthorized`].
    ///
    /// Для тестов ленивой валидации ключа (этап 6): экраны фиксируют
    /// `Unauthorized` и возвращают пользователя на Onboarding.
    pub fn set_unauthorized(&self, value: bool) {
        *self.unauthorized.lock().expect("unauthorized poisoned") = value;
    }
}

impl MangaApi for MockMangaApi {
    fn validate_key(&self, key: &SecretString) -> ValidateKeyFuture {
        let key = key.clone();
        async_compat::Compat::new(Box::pin(
            async move { Ok(key.expose_secret() == MOCK_API_KEY) },
        ))
    }

    fn list_galleries(&self, page: u32, per_page: Option<u32>) -> GalleryListFuture {
        let per_page = per_page.unwrap_or(25).max(1) as usize;
        let unauthorized = Arc::clone(&self.unauthorized);
        async_compat::Compat::new(Box::pin(async move {
            if *unauthorized.lock().expect("unauthorized poisoned") {
                return Err(ApiError::Unauthorized("mock: ключ не принят".into()));
            }
            let all = mock_galleries();
            let start = page.saturating_sub(1) as usize * per_page;
            let result: Vec<_> = all.into_iter().skip(start).take(per_page).collect();
            Ok(Pagination {
                result,
                num_pages: Some(MOCK_GALLERY_COUNT.div_ceil(per_page as u64) as u32),
                per_page: Some(per_page as u32),
                total: Some(MOCK_GALLERY_COUNT),
            })
        }))
    }

    fn search(&self, query: &str, page: u32) -> GalleryListFuture {
        let query = query.trim().to_lowercase();
        let unauthorized = Arc::clone(&self.unauthorized);
        async_compat::Compat::new(Box::pin(async move {
            if *unauthorized.lock().expect("unauthorized poisoned") {
                return Err(ApiError::Unauthorized("mock: ключ не принят".into()));
            }
            // Эндпоинт всегда отдаёт 25 на страницу — `per_page` не
            // отправляется (§2.2).
            let per_page = 25usize;
            let matched: Vec<_> = mock_galleries()
                .into_iter()
                .filter(|item| item.display_title().to_lowercase().contains(&query))
                .collect();
            let total = matched.len() as u64;
            let num_pages = if total == 0 {
                1
            } else {
                total.div_ceil(per_page as u64) as u32
            };
            let start = page.saturating_sub(1) as usize * per_page;
            let result: Vec<_> = matched.into_iter().skip(start).take(per_page).collect();
            Ok(Pagination {
                result,
                num_pages: Some(num_pages),
                per_page: Some(per_page as u32),
                total: Some(total),
            })
        }))
    }

    fn gallery(&self, id: u64) -> GalleryFuture {
        let unauthorized = Arc::clone(&self.unauthorized);
        async_compat::Compat::new(Box::pin(async move {
            if *unauthorized.lock().expect("unauthorized poisoned") {
                return Err(ApiError::Unauthorized("mock: ключ не принят".into()));
            }
            Ok(mock_gallery(id))
        }))
    }

    fn popular(&self) -> GalleryListFuture {
        async_compat::Compat::new(Box::pin(async move {
            // Реальный эндпоинт может вернуть «голый» массив без конверта —
            // мок возвращает список без метаданных пагинации.
            let result = mock_galleries().into_iter().take(10).collect();
            Ok(Pagination {
                result,
                num_pages: None,
                per_page: None,
                total: None,
            })
        }))
    }

    fn random(&self) -> RandomGalleryFuture {
        let random_ix = Arc::clone(&self.random_ix);
        async_compat::Compat::new(Box::pin(async move {
            let mut ix = random_ix.lock().expect("random_ix poisoned");
            *ix = if *ix >= MOCK_GALLERY_COUNT {
                1
            } else {
                *ix + 1
            };
            Ok(RandomGallery { id: *ix })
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

/// Мок-галереи для экранов Library/Details: 30 нейтральных записей
/// (пагинация по 25 — как в реальном API: две страницы). Контента реального
/// сервиса нет (раздел 16 `AGENTS.md`).
pub fn mock_galleries() -> Vec<GalleryListItem> {
    (1..=MOCK_GALLERY_COUNT)
        .map(|id| GalleryListItem {
            id,
            media_id: format!("000{id:06}"),
            english_title: Some(format!("Gallery {id} (mock)")),
            japanese_title: None,
            thumbnail: Some(format!("galleries/000{id:06}/thumb.webp")),
            thumbnail_width: Some(250),
            thumbnail_height: Some(356),
            num_pages: 2,
            num_favorites: 2,
            tag_ids: vec![2937, 17249],
            blacklisted: false,
        })
        .collect()
}

/// Мок-детали галереи для экрана Details (форма как в живом ответе:
/// `title`-объект, `tags`, `pages`).
pub fn mock_gallery(id: u64) -> Gallery {
    Gallery {
        id,
        media_id: format!("000{id:06}"),
        title: GalleryTitle {
            english: Some(format!("Gallery {id} (mock)")),
            japanese: None,
            pretty: Some(format!("Gallery {id} (mock)")),
        },
        cover: Some(ImageInfo {
            path: format!("galleries/000{id:06}/cover.jpg"),
            width: 350,
            height: 518,
        }),
        thumbnail: Some(ImageInfo {
            path: format!("galleries/000{id:06}/thumb.jpg"),
            width: 250,
            height: 370,
        }),
        scanlator: String::new(),
        upload_date: Some(1_653_241_615),
        tags: vec![Tag {
            id: 2937,
            tag_type: "tag".into(),
            name: "mock".into(),
            slug: "mock".into(),
            url: "/tag/mock/".into(),
            count: 1,
            description: None,
        }],
        num_pages: 2,
        num_favorites: 2,
        pages: (1..=2)
            .map(|number| PageInfo {
                number,
                path: format!("galleries/000{id:06}/{number}.jpg"),
                width: 800,
                height: 1200,
                thumbnail: Some(format!("galleries/000{id:06}/{number}t.jpg")),
                thumbnail_width: Some(200),
                thumbnail_height: Some(300),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_list_paginates() {
        let api = MockMangaApi::new();
        let page1 = api.list_galleries(1, None).await.unwrap();
        assert_eq!(page1.result.len(), 25);
        assert_eq!(page1.num_pages, Some(2));
        assert_eq!(page1.total, Some(30));

        let page2 = api.list_galleries(2, None).await.unwrap();
        assert_eq!(page2.result.len(), 5);
        assert_eq!(page2.result[0].id, 26);
    }

    #[tokio::test]
    async fn mock_search_filters() {
        let api = MockMangaApi::new();
        let page = api.search("Gallery 7 (mock)", 1).await.unwrap();
        assert_eq!(page.result.len(), 1);
        assert_eq!(page.result[0].id, 7);

        // Пустой запрос — весь список.
        let all = api.search("", 1).await.unwrap();
        assert_eq!(all.total, Some(30));
    }

    #[tokio::test]
    async fn mock_gallery_detail_shape() {
        let api = MockMangaApi::new();
        let gallery = api.gallery(7).await.unwrap();
        assert_eq!(gallery.id, 7);
        assert_eq!(gallery.display_title(), "Gallery 7 (mock)");
        assert_eq!(gallery.pages.len(), 2);
        assert_eq!(gallery.tags[0].tag_type, "tag");
    }

    #[tokio::test]
    async fn mock_random_cycles() {
        let api = MockMangaApi::new();
        let first = api.random().await.unwrap().id;
        let second = api.random().await.unwrap().id;
        assert_ne!(first, second);
        assert!((1..=MOCK_GALLERY_COUNT).contains(&first));
    }

    #[tokio::test]
    async fn mock_key_validation() {
        let api = MockMangaApi::new();
        assert!(
            api.validate_key(&SecretString::from(MOCK_API_KEY.to_string()))
                .await
                .unwrap()
        );
        assert!(
            !api.validate_key(&SecretString::from("wrong".to_string()))
                .await
                .unwrap()
        );
    }

    /// Инъекция «ключ не принят» (этап 6): контент-эндпоинты возвращают
    /// `Unauthorized`, проверка ключа не затрагивается; сброс флага
    /// возвращает обычное поведение.
    #[tokio::test]
    async fn unauthorized_hook_blocks_content_endpoints() {
        let api = MockMangaApi::new();
        api.set_unauthorized(true);

        assert!(
            matches!(
                api.list_galleries(1, None).await,
                Err(ApiError::Unauthorized(_))
            ),
            "list_galleries должен вернуть Unauthorized"
        );
        assert!(
            matches!(api.search("test", 1).await, Err(ApiError::Unauthorized(_))),
            "search должен вернуть Unauthorized"
        );
        assert!(
            matches!(api.gallery(1).await, Err(ApiError::Unauthorized(_))),
            "gallery должен вернуть Unauthorized"
        );
        // Проверка ключа — отдельный путь (её делает Onboarding).
        assert!(
            api.validate_key(&SecretString::from(MOCK_API_KEY.to_string()))
                .await
                .unwrap()
        );

        api.set_unauthorized(false);
        assert!(api.list_galleries(1, None).await.is_ok());
        assert!(api.gallery(1).await.is_ok());
    }
}
