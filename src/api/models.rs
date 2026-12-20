//! Модели данных nhentai API v2 (§2 `AGENTS.md`).

use serde::{Deserialize, Serialize};

/// Ответ `GET /user/profile` (проверка ключа, §2.1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// Имя пользователя.
    pub username: String,
}

/// Галерея (§2.2): список страниц входит в объект (`pages`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gallery {
    /// Числовой ID галереи.
    pub id: u64,
    /// Название.
    pub title: String,
    /// Идентификатор медиа (для URL страниц, §2.3).
    pub media_id: String,
    /// Число страниц.
    pub num_pages: u32,
    /// Страницы галереи.
    #[serde(default)]
    pub pages: Vec<Page>,
}

/// Страница галереи (§2.3): `t` — тип (`j`/`p`/`g`), `w`/`h` — размеры.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    /// Тип файла: `j` (jpeg), `p` (png), `g` (gif).
    pub t: String,
    /// Ширина в пикселях.
    pub w: u32,
    /// Высота в пикселях.
    pub h: u32,
}

/// Пагинированный список (§2.2: `Pagination<T>`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryList {
    /// Галереи текущей страницы.
    pub galleries: Vec<Gallery>,
    /// Номер страницы (1-based).
    pub page: u32,
    /// Всего страниц.
    pub pages: u32,
}
