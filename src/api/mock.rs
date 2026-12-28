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
    TagType,
};
use super::{
    GalleryFuture, GalleryListFuture, MangaApi, RandomGalleryFuture, TagListFuture,
    ValidateKeyFuture,
};

/// Ключ, который принимает mock (тестовый, не настоящий).
pub const MOCK_API_KEY: &str = "mock-api-key";

/// Число мок-галерей (пагинация по 25 — как в реальном API: две страницы).
pub const MOCK_GALLERY_COUNT: u64 = 30;

/// Число мок-тегов на тип (пагинация по 25 — две страницы).
pub const MOCK_TAG_COUNT: u64 = 30;

/// База ID мок-тегов: галереи мок-каталога получают теги
/// `MOCK_TAG_ID_BASE + (id % MOCK_TAG_COUNT)` — клик по любому мок-тегу
/// возвращает непустой список галерей (тест навигации «тег → галереи»).
pub const MOCK_TAG_ID_BASE: u64 = 1001;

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
    favorites: Arc<Mutex<Vec<u64>>>,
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
    /// [`MangaApi::gallery`], [`MangaApi::list_tags`],
    /// [`MangaApi::tagged_galleries`]) возвращают
    /// [`ApiError::Unauthorized`].
    ///
    /// Для тестов ленивой валидации ключа (этап 6): экраны фиксируют
    /// `Unauthorized` и возвращают пользователя на Onboarding.
    pub fn set_unauthorized(&self, value: bool) {
        *self.unauthorized.lock().expect("unauthorized poisoned") = value;
    }
}

impl MangaApi for MockMangaApi {
    fn favorites(&self, _: &SecretString, page: u32) -> GalleryListFuture {
        let favorites = self.favorites.lock().unwrap();
        let total = favorites.len();
        let result = favorites
            .iter()
            .rev()
            .skip(page.saturating_sub(1) as usize * 25)
            .take(25)
            .filter_map(|id| {
                mock_galleries()
                    .into_iter()
                    .find(|gallery| gallery.id == *id)
            })
            .collect();
        async_compat::Compat::new(Box::pin(async move {
            Ok(Pagination {
                result,
                num_pages: Some(total.div_ceil(25) as u32),
                per_page: Some(25),
                total: Some(total as u64),
            })
        }))
    }

    fn favorite(
        &self,
        _: &SecretString,
        id: u64,
        set: Option<bool>,
    ) -> super::AccountFuture<super::models::Favorite> {
        let favorites = self.favorites.clone();
        async_compat::Compat::new(Box::pin(async move {
            let mut favorites = favorites.lock().unwrap();
            match set {
                Some(true) if !favorites.contains(&id) => favorites.push(id),
                Some(false) => favorites.retain(|saved| *saved != id),
                _ => (),
            }
            Ok(super::models::Favorite {
                favorited: favorites.contains(&id),
            })
        }))
    }

    fn comments(
        &self,
        _: &SecretString,
        _: u64,
        page: u32,
    ) -> super::AccountFuture<Pagination<super::models::Comment>> {
        async_compat::Compat::new(Box::pin(async move {
            Ok(Pagination {
                result: if page == 1 {
                    vec![super::models::Comment {
                        poster: mock_profile(2),
                        body: "A sample comment on a demo gallery.".into(),
                        post_date: 1_700_000_000,
                    }]
                } else {
                    vec![]
                },
                num_pages: Some(1),
                per_page: Some(20),
                total: Some(1),
            })
        }))
    }

    fn profile(
        &self,
        _: &SecretString,
        user: Option<(u64, &str)>,
    ) -> super::AccountFuture<super::models::PublicProfile> {
        let profile = mock_profile(user.map_or(1, |(id, _)| id));
        async_compat::Compat::new(Box::pin(async move { Ok(profile) }))
    }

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

    fn search(&self, query: &str, page: u32, _sort: Option<&str>) -> GalleryListFuture {
        let query = query.trim().to_lowercase();
        let unauthorized = Arc::clone(&self.unauthorized);
        // Пресет фильтров (этап 7b): мок понимает синтаксис компиляции
        // [`Filters::compile`](crate::settings::Filters::compile): `language:<lang>`
        // игнорируется в мок-поиске, `-tag:<slug>` исключает галереи
        // с мок-тегом; остальные слова — подстрока названия (как раньше).
        // Подборка по тегу с фильтрами передаёт имя в кавычках, включая пробелы.
        let (scope, query) = if let Some((kind, tail)) = query.split_once(":\"")
            && let Some(ty) = TagType::ALL.iter().find(|ty| ty.as_str() == kind)
            && let Some((name, rest)) = tail.split_once('"')
        {
            let id = mock_tags(*ty)
                .into_iter()
                .find(|t| t.name.to_lowercase() == name)
                .map(|t| t.id);
            (Some(id), rest)
        } else {
            (None, query.as_str())
        };
        let mut excluded_tag_ids: Vec<u64> = Vec::new();
        let mut words: Vec<&str> = Vec::new();
        let mut page_filter = None;
        for token in query.split_whitespace() {
            if let Some(slug) = token.strip_prefix("-tag:") {
                if let Some(tag) = mock_tags(TagType::Tag).into_iter().find(|t| t.slug == slug) {
                    excluded_tag_ids.push(tag.id);
                }
            } else if let Some(condition) = token.strip_prefix("pages:") {
                let value = condition.trim_start_matches(['<', '>', '=']);
                page_filter = value
                    .parse::<u32>()
                    .ok()
                    .map(|n| (condition[..condition.len() - value.len()].to_string(), n));
            } else if token.starts_with("language:") {
                // Мок-поиск оставляет проверку языка тестам каталога.
            } else {
                words.push(token);
            }
        }
        let needle = words.join(" ");
        async_compat::Compat::new(Box::pin(async move {
            if *unauthorized.lock().expect("unauthorized poisoned") {
                return Err(ApiError::Unauthorized("mock: ключ не принят".into()));
            }
            // Эндпоинт всегда отдаёт 25 на страницу — `per_page` не
            // отправляется (§2.2).
            let per_page = 25usize;
            let matched: Vec<_> = mock_galleries()
                .into_iter()
                .filter(|item| {
                    page_filter
                        .as_ref()
                        .is_none_or(|(op, n)| match op.as_str() {
                            ">" => item.num_pages > *n,
                            ">=" => item.num_pages >= *n,
                            "<" => item.num_pages < *n,
                            "<=" => item.num_pages <= *n,
                            _ => item.num_pages == *n,
                        })
                })
                .filter(|item| {
                    scope.is_none_or(|id| id.is_some_and(|id| item.tag_ids.contains(&id)))
                })
                .filter(|item| item.display_title().to_lowercase().contains(&needle))
                .filter(|item| !item.tag_ids.iter().any(|id| excluded_tag_ids.contains(id)))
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

    fn list_tags(&self, tag_type: TagType, page: u32, per_page: Option<u32>) -> TagListFuture {
        let per_page = per_page.unwrap_or(25).max(1) as usize;
        let unauthorized = Arc::clone(&self.unauthorized);
        async_compat::Compat::new(Box::pin(async move {
            if *unauthorized.lock().expect("unauthorized poisoned") {
                return Err(ApiError::Unauthorized("mock: ключ не принят".into()));
            }
            let all = mock_tags(tag_type);
            let start = page.saturating_sub(1) as usize * per_page;
            let result: Vec<_> = all.into_iter().skip(start).take(per_page).collect();
            Ok(Pagination {
                result,
                num_pages: Some(MOCK_TAG_COUNT.div_ceil(per_page as u64) as u32),
                per_page: Some(per_page as u32),
                total: Some(MOCK_TAG_COUNT),
            })
        }))
    }

    fn tags_by_ids(&self, ids: &[u64]) -> crate::api::TagsByIdFuture {
        let tags = TagType::ALL
            .into_iter()
            .flat_map(mock_tags)
            .filter(|tag| ids.contains(&tag.id))
            .collect();
        async_compat::Compat::new(Box::pin(async move { Ok(tags) }))
    }

    fn search_tags(&self, tag_type: TagType, query: &str) -> TagListFuture {
        let all = self.list_tags(tag_type, 1, Some(MOCK_TAG_COUNT as u32));
        let prefix = query.trim().to_lowercase();
        async_compat::Compat::new(Box::pin(async move {
            let mut page = all.await?;
            page.result.retain(|tag| {
                tag.name.to_lowercase().starts_with(&prefix) || tag.slug.starts_with(&prefix)
            });
            page.total = None;
            Ok(page)
        }))
    }

    fn tagged_galleries(
        &self,
        tag_id: u64,
        page: u32,
        per_page: Option<u32>,
        _sort: Option<&str>,
    ) -> GalleryListFuture {
        let per_page = per_page.unwrap_or(25).max(1) as usize;
        let unauthorized = Arc::clone(&self.unauthorized);
        async_compat::Compat::new(Box::pin(async move {
            if *unauthorized.lock().expect("unauthorized poisoned") {
                return Err(ApiError::Unauthorized("mock: ключ не принят".into()));
            }
            // Галереи мок-каталога несут детерминированные теги
            // `MOCK_TAG_ID_BASE + (id % MOCK_TAG_COUNT)` — фильтр по `tag_id`.
            let matched: Vec<_> = mock_galleries()
                .into_iter()
                .filter(|item| item.tag_ids.contains(&tag_id))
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
}

fn mock_profile(id: u64) -> super::models::PublicProfile {
    super::models::PublicProfile {
        id,
        username: format!("Demo user {id}"),
        slug: format!("tester-{id}"),
        avatar_url: String::new(),
        about: "A sample profile.".into(),
        favorite_tags: "demo".into(),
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
///
/// Галереи с детерминированными нейтральными тегами разных типов.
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
            tag_ids: mock_gallery_tags(id)
                .into_iter()
                .map(|tag| tag.id)
                .collect(),
            blacklisted: false,
        })
        .collect()
}

/// Мок-теги одного типа: 30 нейтральных записей (пагинация по 25 — две
/// страницы). Данные выдуманные — контента реального сервиса нет.
pub fn mock_tags(tag_type: TagType) -> Vec<Tag> {
    (1..=MOCK_TAG_COUNT)
        .map(|id| mock_tag(tag_type, id))
        .collect()
}

fn mock_tag(tag_type: TagType, id: u64) -> Tag {
    let offset = match tag_type {
        TagType::Artist => 0,
        TagType::Group => 100,
        TagType::Parody => 200,
        TagType::Character => 300,
        TagType::Language => 400,
        TagType::Category => 500,
        TagType::Tag => 600,
    };
    let english = tag_type == TagType::Language && id == 1;
    Tag {
        id: MOCK_TAG_ID_BASE + offset + (id - 1),
        tag_type: tag_type.as_str().to_string(),
        name: if english {
            "english".into()
        } else {
            format!("{} {} (mock)", tag_type.as_str(), id)
        },
        slug: if english {
            "english".into()
        } else {
            format!("{}-{}", tag_type.as_str(), id)
        },
        url: format!("/tags/{}/{}", tag_type.as_str(), id),
        count: (id * 7) % 100 + 1,
        description: None,
    }
}

fn mock_gallery_tags(id: u64) -> Vec<Tag> {
    let first = id % MOCK_TAG_COUNT + 1;
    let second = (id + 14) % MOCK_TAG_COUNT + 1;
    let mut tags = vec![
        mock_tag(TagType::Tag, first),
        mock_tag(TagType::Tag, second),
        mock_tag(TagType::Artist, first),
        mock_tag(TagType::Artist, second),
    ];
    if !id.is_multiple_of(4) {
        tags.push(mock_tag(TagType::Group, first));
    }
    if !id.is_multiple_of(3) {
        tags.push(mock_tag(TagType::Parody, first));
    }
    if !id.is_multiple_of(5) {
        tags.push(mock_tag(TagType::Character, first));
        tags.push(mock_tag(TagType::Character, second));
    }
    tags.push(mock_tag(TagType::Language, 1));
    tags.push(mock_tag(TagType::Category, first));
    tags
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
        tags: mock_gallery_tags(id),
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
        let page = api.search("Gallery 7 (mock)", 1, None).await.unwrap();
        assert_eq!(page.result.len(), 1);
        assert_eq!(page.result[0].id, 7);

        // Пустой запрос — весь список.
        let all = api.search("", 1, None).await.unwrap();
        assert_eq!(all.total, Some(30));
    }

    /// Поиск понимает компилированный пресет фильтров (этап 7b): `-tag:<slug>`
    /// исключает галереи с мок-тегом, `language:<lang>` игнорируется (в
    /// мок-данных нет языка), остальные слова — подстрока названия.
    #[tokio::test]
    async fn mock_search_applies_filter_preset() {
        let api = MockMangaApi::new();

        // Языковой фильтр мок игнорирует: список не меняется.
        let lang = api.search("language:japanese", 1, None).await.unwrap();
        assert_eq!(lang.total, Some(30));

        // Тег tag-1 несут галереи 30 и 16: остаются 28 работ.
        let excluded = api.search("-tag:tag-1", 1, None).await.unwrap();
        assert_eq!(excluded.total, Some(28));
        assert!(
            !excluded
                .result
                .iter()
                .any(|item| item.id == 30 || item.id == 16),
            "галереи с исключённым тегом должны отсутствовать"
        );

        // Компиляция пресета: язык + исключение + слово.
        let combined = api
            .search("language:english -tag:tag-1 Gallery 5", 1, None)
            .await
            .unwrap();
        assert_eq!(combined.total, Some(1));
        assert_eq!(combined.result[0].id, 5);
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

    /// Список тегов: пагинация и соответствие типа (этап 7a).
    #[tokio::test]
    async fn mock_list_tags_paginates() {
        let api = MockMangaApi::new();
        let page1 = api.list_tags(TagType::Artist, 1, None).await.unwrap();
        assert_eq!(page1.result.len(), 25);
        assert_eq!(page1.num_pages, Some(2));
        assert_eq!(page1.total, Some(MOCK_TAG_COUNT));
        assert!(
            page1.result.iter().all(|tag| tag.tag_type == "artist"),
            "все теги должны быть запрошенного типа"
        );

        let page2 = api.list_tags(TagType::Artist, 2, None).await.unwrap();
        assert_eq!(page2.result.len(), 5);
        assert_eq!(page2.result[0].id, MOCK_TAG_ID_BASE + 25);
    }

    #[tokio::test]
    async fn artist_outside_first_page_is_searchable() {
        let api = MockMangaApi::new();
        let found = api.search_tags(TagType::Artist, "artist-29").await.unwrap();
        assert_eq!(found.result[0].id, MOCK_TAG_ID_BASE + 28);
        assert_eq!(found.result[0].tag_type, "artist");
    }

    /// Галереи по тегу: фильтр по `tag_id` (этап 7a). Мок-галереи несут
    /// детерминированные теги — каждый мок-тег даёт непустой список.
    #[tokio::test]
    async fn mock_tagged_galleries_filters_by_tag() {
        let api = MockMangaApi::new();
        for tag in mock_tags(TagType::Tag) {
            let page = api.tagged_galleries(tag.id, 1, None, None).await.unwrap();
            assert!(
                !page.result.is_empty(),
                "тег {} должен давать непустой список",
                tag.id
            );
            assert!(
                page.result
                    .iter()
                    .all(|item| item.tag_ids.contains(&tag.id)),
            );
        }

        // Неизвестный тег — пустой список (но без ошибки).
        let empty = api.tagged_galleries(999_999, 1, None, None).await.unwrap();
        assert!(empty.result.is_empty());
        assert_eq!(empty.total, Some(0));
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
            matches!(
                api.search("test", 1, None).await,
                Err(ApiError::Unauthorized(_))
            ),
            "search должен вернуть Unauthorized"
        );
        assert!(
            matches!(api.gallery(1).await, Err(ApiError::Unauthorized(_))),
            "gallery должен вернуть Unauthorized"
        );
        assert!(
            matches!(
                api.list_tags(TagType::Tag, 1, None).await,
                Err(ApiError::Unauthorized(_))
            ),
            "list_tags должен вернуть Unauthorized"
        );
        assert!(
            matches!(
                api.tagged_galleries(1, 1, None, None).await,
                Err(ApiError::Unauthorized(_))
            ),
            "tagged_galleries должен вернуть Unauthorized"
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
        assert!(api.list_tags(TagType::Tag, 1, None).await.is_ok());
        assert!(api.tagged_galleries(1, 1, None, None).await.is_ok());
    }
}
