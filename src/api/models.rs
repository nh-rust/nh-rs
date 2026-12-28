//! Модели данных nhentai API v2 (§2 `AGENTS.md`).
//!
//! Схемы проверены по записанным живым ответам сервиса (референсный клиент
//! nhentaipy, каталог `payloads/` — см. журнал решений раздела 18 `AGENTS.md`):
//! конверт пагинации `{result, num_pages, per_page, total}`, элементы списка —
//! [`GalleryListItem`], детали — [`Gallery`] с объектом `title`, `cover` /
//! `thumbnail`, `tags` и `pages`. Все необязательные поля — `Option` или
//! `#[serde(default)]`: сервис может дополнять схемы, клиент не должен падать.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

/// Ответ `GET /user` (проверка ключа, §2.1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// Имя пользователя.
    pub username: String,
}

/// Состояние галереи в избранном аккаунта.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Favorite {
    pub(crate) favorited: bool,
}

/// Общедоступные поля профиля nhentai.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct PublicProfile {
    pub(crate) id: u64,
    pub(crate) username: String,
    pub(crate) slug: String,
    pub(crate) avatar_url: String,
    #[serde(default)]
    pub(crate) about: String,
    #[serde(default)]
    pub(crate) favorite_tags: String,
}

/// Комментарий к галерее.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Comment {
    pub(crate) poster: PublicProfile,
    pub(crate) body: String,
    pub(crate) post_date: i64,
}

/// Пагинированный список: конверт `{result, num_pages, per_page, total}`.
///
/// Десериализатор лоялен (§2.2): принимает и конверт-объект, и «голый» массив
/// — эндпоинт `/galleries/popular` в записанных живых ответах отдаёт массив
/// без конверта; тогда `num_pages`/`per_page`/`total` остаются `None`.
#[derive(Debug, Clone, Serialize)]
pub struct Pagination<T> {
    /// Элементы текущей страницы.
    pub result: Vec<T>,
    /// Всего страниц (если сервис вернул конверт).
    pub num_pages: Option<u32>,
    /// Размер страницы (если сервис вернул конверт).
    pub per_page: Option<u32>,
    /// Всего элементов (если сервис вернул конверт).
    pub total: Option<u64>,
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Pagination<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PaginationVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for PaginationVisitor<T> {
            type Value = Pagination<T>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("pagination envelope or bare array")
            }

            /// «Голый» массив (например, ответ `/galleries/popular`).
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut result = Vec::new();
                while let Some(item) = seq.next_element()? {
                    result.push(item);
                }
                Ok(Pagination {
                    result,
                    num_pages: None,
                    per_page: None,
                    total: None,
                })
            }

            /// Конверт `{result, num_pages, per_page, total}`.
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                // Ручной обход ключей: неизвестные поля пропускаются,
                // отсутствующие остаются `None` — сервис может дополнять
                // схемы (§2.2).
                let mut result: Vec<T> = Vec::new();
                let mut num_pages: Option<u32> = None;
                let mut per_page: Option<u32> = None;
                let mut total: Option<u64> = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "result" | "data" => result = map.next_value()?,
                        "num_pages" => num_pages = map.next_value()?,
                        "per_page" => per_page = map.next_value()?,
                        "total" => total = map.next_value()?,
                        _ => {
                            map.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(Pagination {
                    result,
                    num_pages,
                    per_page,
                    total,
                })
            }
        }

        deserializer.deserialize_any(PaginationVisitor(PhantomData))
    }
}

/// Элемент списочных эндпоинтов (`/galleries`, `/search`, `/galleries/popular`,
/// `/galleries/{id}/related`): карточка галереи без деталей.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryListItem {
    /// Числовой ID галереи.
    pub id: u64,
    /// Идентификатор медиа (основа URL страниц, §2.3).
    pub media_id: String,
    /// Название на английском (в живых ответах встречается не всегда).
    #[serde(default)]
    pub english_title: Option<String>,
    /// Название на японском.
    #[serde(default)]
    pub japanese_title: Option<String>,
    /// Путь миниатюры (относительный, вида `galleries/{media_id}/thumb.webp`).
    #[serde(default)]
    pub thumbnail: Option<String>,
    /// Ширина миниатюры.
    #[serde(default)]
    pub thumbnail_width: Option<u32>,
    /// Высота миниатюры.
    #[serde(default)]
    pub thumbnail_height: Option<u32>,
    /// Число страниц.
    #[serde(default)]
    pub num_pages: u32,
    /// Число избранного.
    #[serde(default)]
    pub num_favorites: u64,
    /// ID тегов галереи.
    #[serde(default)]
    pub tag_ids: Vec<u64>,
    /// Галерея в чёрном списке пользователя.
    #[serde(default)]
    pub blacklisted: bool,
}

impl GalleryListItem {
    /// Отображаемое название: english → japanese → media_id.
    pub fn display_title(&self) -> &str {
        self.english_title
            .as_deref()
            .or(self.japanese_title.as_deref())
            .unwrap_or(&self.media_id)
    }
}

/// Детали галереи (`GET /galleries/{id}`): полная карточка со страницами.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gallery {
    /// Числовой ID галереи.
    pub id: u64,
    /// Идентификатор медиа (основа URL страниц, §2.3).
    pub media_id: String,
    /// Названия галереи.
    #[serde(default)]
    pub title: GalleryTitle,
    /// Обложка.
    #[serde(default)]
    pub cover: Option<ImageInfo>,
    /// Миниатюра.
    #[serde(default)]
    pub thumbnail: Option<ImageInfo>,
    /// Скранейтор (если указан).
    #[serde(default)]
    pub scanlator: String,
    /// Дата загрузки (unix, секунды).
    #[serde(default)]
    pub upload_date: Option<i64>,
    /// Теги галереи.
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// Число страниц.
    #[serde(default)]
    pub num_pages: u32,
    /// Число избранного.
    #[serde(default)]
    pub num_favorites: u64,
    /// Страницы галереи (§2.2: страницы входят в объект галереи).
    #[serde(default)]
    pub pages: Vec<PageInfo>,
}

impl Gallery {
    /// Список авторов для ссылок и локальных карточек.
    pub(crate) fn artists(&self) -> Vec<Tag> {
        self.tags
            .iter()
            .filter(|tag| tag.is_artist())
            .cloned()
            .collect()
    }

    /// Относительный путь миниатюры галереи, с обложкой в качестве запасного варианта.
    pub fn preview_path(&self) -> Option<&str> {
        [&self.thumbnail, &self.cover]
            .into_iter()
            .flatten()
            .map(|image| image.path.as_str())
            .find(|path| !path.is_empty())
    }

    /// Отображаемое название: pretty → english → japanese → media_id.
    pub fn display_title(&self) -> &str {
        self.title
            .pretty
            .as_deref()
            .or(self.title.english.as_deref())
            .or(self.title.japanese.as_deref())
            .unwrap_or(&self.media_id)
    }
}

/// Объект `title` в деталях галереи.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GalleryTitle {
    /// Название на английском.
    #[serde(default)]
    pub english: Option<String>,
    /// Название на японском.
    #[serde(default)]
    pub japanese: Option<String>,
    /// Короткое («красивое») название.
    #[serde(default)]
    pub pretty: Option<String>,
}

/// Изображение с размерами (`cover`/`thumbnail` в деталях галереи).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInfo {
    /// Относительный путь (вида `galleries/{media_id}/cover.jpg`).
    pub path: String,
    /// Ширина в пикселях.
    #[serde(default)]
    pub width: u32,
    /// Высота в пикселях.
    #[serde(default)]
    pub height: u32,
}

/// Тег галереи (поле `type` переименовано в `tag_type` — `type` ключевое слово Rust).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    /// Числовой ID тега.
    pub id: u64,
    /// Тип тега: `tag`, `artist`, `parody`, `category`, `language`, `group`.
    #[serde(rename = "type")]
    pub tag_type: String,
    /// Отображаемое имя.
    #[serde(default)]
    pub name: String,
    /// Слаг (для URL).
    #[serde(default)]
    pub slug: String,
    /// URL на сайте сервиса.
    #[serde(default)]
    pub url: String,
    /// Число галерей с тегом.
    #[serde(default)]
    pub count: u64,
    /// Описание (есть не у всех тегов).
    #[serde(default)]
    pub description: Option<String>,
}

impl Tag {
    /// Только именованные авторы; группы и переводчики не заменяют автора.
    pub(crate) fn is_artist(&self) -> bool {
        self.tag_type == "artist" && !self.name.trim().is_empty()
    }
}

/// Тип тега (`GET /tags/{type}`, этап 7a).
///
/// Значения сериализуются lowercase — как в URL-пути и в поле `type`
/// ответов сервиса. [`TagType::ALL`] — порядок вкладок экрана «Теги».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TagType {
    /// Контент-тег.
    Tag,
    /// Автор (artist).
    Artist,
    /// Пародия (parody) — оригинальное произведение.
    Parody,
    /// Категория (category).
    Category,
    /// Язык (language).
    Language,
    /// Группа (group) — сканлейт-группа.
    Group,
    /// Персонаж (character).
    Character,
}

impl TagType {
    /// Порядок групп тегов в сведениях о галерее на ПК и в браузере.
    pub(crate) const GALLERY_ORDER: [Self; 7] = [
        Self::Artist,
        Self::Group,
        Self::Parody,
        Self::Character,
        Self::Tag,
        Self::Category,
        Self::Language,
    ];

    /// Все типы в порядке отображения (вкладки экрана «Теги»).
    pub const ALL: [TagType; 7] = [
        TagType::Tag,
        TagType::Artist,
        TagType::Group,
        TagType::Parody,
        TagType::Character,
        TagType::Category,
        TagType::Language,
    ];

    /// Значение для URL-пути (`GET /tags/{type}`).
    pub fn as_str(&self) -> &'static str {
        match self {
            TagType::Tag => "tag",
            TagType::Artist => "artist",
            TagType::Parody => "parody",
            TagType::Category => "category",
            TagType::Language => "language",
            TagType::Group => "group",
            TagType::Character => "character",
        }
    }

    /// Русская подпись для UI (вкладки экрана «Теги»).
    pub fn label_ru(&self) -> &'static str {
        match self {
            TagType::Tag => "Теги",
            TagType::Artist => "Авторы",
            TagType::Group => "Группы",
            TagType::Parody => "Пародии",
            TagType::Character => "Персонажи",
            TagType::Category => "Категории",
            TagType::Language => "Языки",
        }
    }
}

impl fmt::Display for TagType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Страница галереи в деталях (`pages[]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageInfo {
    /// Номер страницы (1-based).
    pub number: u32,
    /// Относительный путь файла страницы
    /// (вида `galleries/{media_id}/{number}.jpg`).
    pub path: String,
    /// Ширина в пикселях.
    #[serde(default)]
    pub width: u32,
    /// Высота в пикселях.
    #[serde(default)]
    pub height: u32,
    /// Путь миниатюры страницы.
    #[serde(default)]
    pub thumbnail: Option<String>,
    /// Ширина миниатюры.
    #[serde(default)]
    pub thumbnail_width: Option<u32>,
    /// Высота миниатюры.
    #[serde(default)]
    pub thumbnail_height: Option<u32>,
}

/// Ответ `GET /galleries/random`: ID случайной галереи.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RandomGallery {
    /// Числовой ID случайной галереи.
    pub id: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Нейтральная фикстура элемента списка (форма как в живых ответах,
    /// данные выдуманные — реального контента сервиса в тестах нет).
    fn fixture_item(id: u64) -> GalleryListItem {
        GalleryListItem {
            id,
            media_id: format!("000{id:06}"),
            english_title: Some(format!("Gallery {id} (fixture)")),
            japanese_title: None,
            thumbnail: Some(format!("galleries/000{id:06}/thumb.webp")),
            thumbnail_width: Some(250),
            thumbnail_height: Some(356),
            num_pages: 16,
            num_favorites: 2,
            tag_ids: vec![2937, 17249],
            blacklisted: false,
        }
    }

    /// Конверт `{result, num_pages, per_page, total}` (§2.2).
    #[test]
    fn pagination_deserializes_envelope() {
        let json = r#"{"result":[],"num_pages":322536,"per_page":2,"total":645035}"#;
        let page: Pagination<GalleryListItem> = serde_json::from_str(json).unwrap();
        assert!(page.result.is_empty());
        assert_eq!(page.num_pages, Some(322536));
        assert_eq!(page.per_page, Some(2));
        assert_eq!(page.total, Some(645035));
    }

    /// «Голый» массив — как в записанном ответе `/galleries/popular`.
    #[test]
    fn pagination_deserializes_bare_array() {
        let json = r#"[{"id":1,"media_id":"000001","num_pages":2}]"#;
        let page: Pagination<GalleryListItem> = serde_json::from_str(json).unwrap();
        assert_eq!(page.result.len(), 1);
        assert_eq!(page.result[0].id, 1);
        assert_eq!(page.num_pages, None);
        assert_eq!(page.per_page, None);
        assert_eq!(page.total, None);
    }

    /// Неполный конверт (нет `total`/`per_page`) — лояльный разбор.
    #[test]
    fn pagination_tolerates_missing_envelope_fields() {
        let json = r#"{"result":[{"id":7,"media_id":"000007","num_pages":3}]}"#;
        let page: Pagination<GalleryListItem> = serde_json::from_str(json).unwrap();
        assert_eq!(page.result.len(), 1);
        assert_eq!(page.num_pages, None);
    }

    /// Детали галереи в форме живого ответа: `title`-объект, `cover`,
    /// `tags` с `type`, `pages` с `number`/`path`/`width`/`height`.
    #[test]
    fn gallery_detail_deserializes_live_shape() {
        let json = r#"{
            "id": 42,
            "media_id": "000042",
            "title": {"english": "Fixture", "japanese": null, "pretty": "Fixture"},
            "cover": {"path": "galleries/000042/cover.jpg", "width": 350, "height": 518},
            "thumbnail": {"path": "galleries/000042/thumb.jpg", "width": 250, "height": 370},
            "scanlator": "",
            "upload_date": 1653241615,
            "tags": [{"id": 2937, "type": "tag", "name": "fixture", "slug": "fixture", "url": "/tag/fixture/", "count": 1}],
            "num_pages": 2,
            "num_favorites": 5,
            "pages": [
                {"number": 1, "path": "galleries/000042/1.jpg", "width": 1280, "height": 1893,
                 "thumbnail": "galleries/000042/1t.jpg", "thumbnail_width": 200, "thumbnail_height": 296},
                {"number": 2, "path": "galleries/000042/2.jpg", "width": 1280, "height": 1893}
            ]
        }"#;
        let gallery: Gallery = serde_json::from_str(json).unwrap();
        assert_eq!(gallery.id, 42);
        assert_eq!(gallery.display_title(), "Fixture");
        assert_eq!(gallery.cover.as_ref().unwrap().width, 350);
        assert_eq!(gallery.tags[0].tag_type, "tag");
        assert_eq!(gallery.pages.len(), 2);
        assert_eq!(gallery.pages[1].number, 2);
        assert_eq!(gallery.pages[1].thumbnail, None);
        assert_eq!(gallery.num_pages, 2);
    }

    /// Минимальные детали (только `id`/`media_id`) — остальное по умолчанию.
    #[test]
    fn gallery_detail_tolerates_minimal_shape() {
        let json = r#"{"id": 7, "media_id": "000007"}"#;
        let gallery: Gallery = serde_json::from_str(json).unwrap();
        assert_eq!(gallery.display_title(), "000007");
        assert!(gallery.pages.is_empty());
        assert!(gallery.tags.is_empty());
        assert!(gallery.cover.is_none());
    }

    /// `RandomGallery`: `{"id": N}`.
    #[test]
    fn random_gallery_deserializes() {
        let random: RandomGallery = serde_json::from_str(r#"{"id": 123}"#).unwrap();
        assert_eq!(random.id, 123);
    }

    /// Отображаемое название элемента списка: english → japanese → media_id.
    #[test]
    fn list_item_display_title_fallbacks() {
        let mut item = fixture_item(1);
        assert_eq!(item.display_title(), "Gallery 1 (fixture)");
        item.english_title = None;
        item.japanese_title = Some("Японское".into());
        assert_eq!(item.display_title(), "Японское");
        item.japanese_title = None;
        assert_eq!(item.display_title(), "000000001");
    }

    /// `TagType`: значения сериализуются lowercase — как в URL-пути
    /// `GET /tags/{type}` и в поле `type` ответов сервиса.
    #[test]
    fn tag_type_serde_lowercase() {
        for (tag_type, expected) in [
            (TagType::Tag, "tag"),
            (TagType::Artist, "artist"),
            (TagType::Parody, "parody"),
            (TagType::Category, "category"),
            (TagType::Language, "language"),
            (TagType::Group, "group"),
            (TagType::Character, "character"),
        ] {
            assert_eq!(tag_type.as_str(), expected);
            assert_eq!(
                serde_json::to_string(&tag_type).unwrap(),
                format!("\"{expected}\"")
            );
            let parsed: TagType = serde_json::from_str(&format!("\"{expected}\"")).unwrap();
            assert_eq!(parsed, tag_type);
        }
        assert_eq!(TagType::ALL.len(), 7);
    }

    /// Поле `type` тега в живом ответе — строка; [`Tag`] лоялен к любому
    /// значению (неизвестный тип не роняет десериализацию).
    #[test]
    fn tag_deserializes_live_shape() {
        let json = r#"{"id":49126,"type":"artist","name":"fixture","slug":"fixture","count":12}"#;
        let tag: Tag = serde_json::from_str(json).unwrap();
        assert_eq!(tag.tag_type, "artist");
        assert_eq!(tag.count, 12);
        // `url`/`description` в живых ответах встречаются не всегда.
        assert!(tag.url.is_empty());
        assert!(tag.description.is_none());
    }
}
