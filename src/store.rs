//! Локальное хранилище закладок, истории чтения и отслеживания авторов и
//! групп (этапы 8a и 9b, §3 `AGENTS.md`).
//!
//! JSON-файлы в `ProjectDirs::data_dir()`:
//! - `bookmarks.json` — избранное: список [`BookmarkEntry`];
//! - `history.json` — история чтения: список [`HistoryEntry`] (не более
//!   [`HISTORY_LIMIT`] записей, свежие сверху);
//! - `followed.json` — отслеживаемые теги (авторы, группы): список
//!   [`FollowedEntry`].
//!
//! Запись атомарная (временный файл + rename, как `settings.toml`); битый или
//! недоступный файл считается пустым списком с `tracing::warn` — приложение
//! не должно падать из-за хранилища. Время — unix-секунды ([`SystemTime`]).
//!
//! Секреты здесь не хранятся (это несекретные данные: id, название, числа).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::settings::{Settings, atomic_write};

/// Лимит записей истории чтения (этап 8a, `PLAN.md`).
pub const HISTORY_LIMIT: usize = 100;

/// Имя файла закладок в `data_dir`.
const BOOKMARKS_FILE: &str = "bookmarks.json";
/// Имя файла истории чтения в `data_dir`.
const HISTORY_FILE: &str = "history.json";
/// Имя файла отслеживаемых тегов в `data_dir`.
const FOLLOWED_FILE: &str = "followed.json";

// Lock the whole read-modify-write, including writes from the background reader.
static BOOKMARK_WRITES: std::sync::Mutex<()> = std::sync::Mutex::new(());
static HISTORY_WRITES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Закладка (избранное): галерея, добавленная пользователем (§3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkEntry {
    /// Числовой ID галереи.
    pub id: u64,
    /// Отображаемое название (для списка; детали перезагружаются из API).
    pub title: String,
    /// Число страниц.
    pub num_pages: u32,
    /// Время добавления в избранное (unix-секунды).
    pub added_at: u64,
    /// Путь превью (может отсутствовать у старой закладки).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    /// Известные авторы работы. В старых записях это поле отсутствует.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artists: Vec<crate::api::Tag>,
    /// Все теги при наличии полного списка; старые записи содержат только авторов.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<crate::api::Tag>>,
}

/// Запись истории чтения: последняя посещённая страница галереи.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    /// Числовой ID галереи.
    pub id: u64,
    /// Отображаемое название.
    pub title: String,
    /// Число страниц.
    pub num_pages: u32,
    /// Последняя открытая страница (1-based).
    pub last_page: usize,
    /// Путь миниатюры; старые записи могут не содержать это поле.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    /// Известные авторы работы. В старых записях это поле отсутствует.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artists: Vec<crate::api::Tag>,
    /// Полные метаданные, доступные и без подключения.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<crate::api::Tag>>,
    /// Время последнего обновления (unix-секунды).
    pub updated_at: u64,
}

/// Снимок отфильтрованной выдачи и непросмотренные ID.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkSnapshot {
    /// Текущие работы. None до первой полной загрузки, включая старые подписки.
    pub works: Option<std::collections::BTreeSet<u64>>,
    /// Новые работы с момента открытия подборки.
    pub unread: std::collections::BTreeSet<u64>,
}
impl WorkSnapshot {
    /// Заменяет список только после загрузки всех страниц.
    pub fn apply(&mut self, ids: std::collections::BTreeSet<u64>) {
        self.unread.retain(|id| ids.contains(id));
        if let Some(previous) = &self.works {
            self.unread.extend(ids.difference(previous).copied());
        }
        self.works = Some(ids);
    }
}

/// Отслеживаемый тег: автор или группа (§3, этап 9b «отслеживание авторов
/// и групп»). Push-уведомлений о новых работах в API нет — список тегов
/// используется для ручного просмотра галерей по тегу (`GET /galleries/tagged`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowedEntry {
    /// Числовой ID тега.
    pub tag_id: u64,
    /// Тип тега: `artist` или `group`.
    pub tag_type: String,
    /// Отображаемое имя (для списка; галереи открываются по `tag_id`).
    pub name: String,
    /// Зафиксированный при подписке пресет. У старых записей появляется при обновлении.
    #[serde(default)]
    pub filters: Option<crate::settings::Filters>,
    /// Снимок и счётчик переживают перезапуск.
    #[serde(default)]
    pub snapshot: WorkSnapshot,
    /// Время добавления к отслеживаемым (unix-секунды).
    pub added_at: u64,
}

/// Путь к файлу хранилища в `data_dir` проекта (`None` — каталоги недоступны).
fn data_path(file_name: &str) -> Option<PathBuf> {
    Settings::project_dirs().map(|dirs| dirs.data_dir().join(file_name))
}

/// Текущее время в unix-секундах (часы «уехали назад» — 0, без паники).
pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Читает список записей из JSON-файла в `dir`. Отсутствующий или битый файл —
/// пустой список (ленивая десериализация, как настройки).
fn load_entries<T: DeserializeOwned>(dir: &Path, file_name: &str) -> Vec<T> {
    let path = dir.join(file_name);
    match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(entries) => entries,
            Err(err) => {
                tracing::warn!(
                    %err,
                    path = %path.display(),
                    "битый файл хранилища — используется пустой список"
                );
                Vec::new()
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(err) => {
            tracing::warn!(
                %err,
                path = %path.display(),
                "не удалось прочитать файл хранилища — используется пустой список"
            );
            Vec::new()
        }
    }
}

/// Атомарно пишет список записей в JSON-файл в `dir`.
fn save_entries<T: Serialize>(dir: &Path, file_name: &str, entries: &[T]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(entries)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    atomic_write(&dir.join(file_name), text.as_bytes())
}

// ---------------------------------------------------------------------------
// Закладки (избранное)
// ---------------------------------------------------------------------------

/// Читает закладки из `dir` (свежие сверху — порядок записи).
pub fn load_bookmarks_in(dir: &Path) -> Vec<BookmarkEntry> {
    load_entries(dir, BOOKMARKS_FILE)
}

/// Записывает закладки в `dir` атомарно.
pub fn save_bookmarks_in(dir: &Path, entries: &[BookmarkEntry]) -> std::io::Result<()> {
    save_entries(dir, BOOKMARKS_FILE, entries)
}

/// Объединяет импортированные закладки с локальными, сохраняя порядок
/// импортированного списка впереди и исключая совпадения по ID.
pub fn import_bookmarks_in(dir: &Path, incoming: Vec<BookmarkEntry>) -> std::io::Result<usize> {
    let _write = BOOKMARK_WRITES
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let mut existing = load_bookmarks_in(dir);
    let mut ids: std::collections::HashSet<_> = existing.iter().map(|entry| entry.id).collect();
    let mut imported = Vec::new();
    for entry in incoming {
        if ids.insert(entry.id) {
            imported.push(entry);
        }
    }
    let count = imported.len();
    imported.append(&mut existing);
    save_bookmarks_in(dir, &imported)?;
    Ok(count)
}

/// Переключает закладку: добавляет (свежую в начало списка) или удаляет по id.
///
/// Возвращает новое состояние («в избранном» или «убрана»). Повторное
/// добавление уже существующей галереи обновляет название и число страниц.
#[cfg(test)]
pub fn toggle_bookmark_in(
    dir: &Path,
    id: u64,
    title: &str,
    num_pages: u32,
    thumbnail: Option<&str>,
    artists: Vec<crate::api::Tag>,
) -> std::io::Result<bool> {
    toggle_bookmark_entry(
        dir,
        BookmarkEntry {
            id,
            title: title.to_owned(),
            num_pages,
            added_at: now_secs(),
            thumbnail: thumbnail.map(str::to_owned),
            artists,
            tags: None,
        },
    )
}

fn toggle_bookmark_entry(dir: &Path, entry: BookmarkEntry) -> std::io::Result<bool> {
    let _write = BOOKMARK_WRITES
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let mut entries = load_bookmarks_in(dir);
    let id = entry.id;
    let position = entries.iter().position(|entry| entry.id == id);
    let bookmarked = match position {
        Some(_) => {
            entries.retain(|entry| entry.id != id);
            false
        }
        None => {
            entries.insert(0, entry);
            true
        }
    };
    save_bookmarks_in(dir, &entries)?;
    Ok(bookmarked)
}

/// Удаляет закладку по id в `dir` (нет записи — no-op).
pub fn remove_bookmark_in(dir: &Path, id: u64) -> std::io::Result<()> {
    let _write = BOOKMARK_WRITES
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let mut entries = load_bookmarks_in(dir);
    let len = entries.len();
    entries.retain(|entry| entry.id != id);
    if entries.len() == len {
        return Ok(());
    }
    save_bookmarks_in(dir, &entries)
}

/// Add a bookmark only if absent, so retrying a web request does not undo it.
#[cfg(feature = "local-web")]
pub(crate) fn add_bookmark(gallery: &crate::api::Gallery) -> std::io::Result<()> {
    let path =
        data_path(BOOKMARKS_FILE).ok_or_else(|| std::io::Error::other("no data directory"))?;
    let dir = path.parent().expect("file has parent");
    let _write = BOOKMARK_WRITES
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let mut entries = load_bookmarks_in(dir);
    if entries.iter().any(|entry| entry.id == gallery.id) {
        return Ok(());
    }
    entries.insert(
        0,
        BookmarkEntry {
            id: gallery.id,
            title: gallery.display_title().to_owned(),
            num_pages: gallery.num_pages.max(gallery.pages.len() as u32),
            added_at: now_secs(),
            thumbnail: gallery.preview_path().map(str::to_owned),
            artists: gallery.artists(),
            tags: Some(gallery.tags.clone()),
        },
    );
    save_bookmarks_in(dir, &entries)
}

/// Удаляет закладку по id из `data_dir` проекта (нет записи — no-op).
pub fn remove_bookmark(id: u64) -> std::io::Result<()> {
    let dir = Settings::project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "каталог данных недоступен")
        })?;
    remove_bookmark_in(&dir, id)
}

/// Есть ли галерея в избранном (`data_dir`).
pub fn is_bookmarked(id: u64) -> bool {
    data_path(BOOKMARKS_FILE).is_some_and(|path| {
        load_bookmarks_in(path.parent().expect("file has parent"))
            .iter()
            .any(|entry| entry.id == id)
    })
}

/// Переключает закладку в `data_dir` проекта. Возвращает новое состояние
/// («в избранном» или «убрана»).
pub fn toggle_bookmark(
    id: u64,
    title: &str,
    num_pages: u32,
    thumbnail: Option<&str>,
    tags: Vec<crate::api::Tag>,
    complete: bool,
) -> std::io::Result<bool> {
    let dir = Settings::project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "каталог данных недоступен")
        })?;
    let artists = tags.iter().filter(|tag| tag.is_artist()).cloned().collect();
    toggle_bookmark_entry(
        &dir,
        BookmarkEntry {
            id,
            title: title.to_owned(),
            num_pages,
            added_at: now_secs(),
            thumbnail: thumbnail.map(str::to_owned),
            artists,
            tags: complete.then_some(tags),
        },
    )
}

// ---------------------------------------------------------------------------
// История чтения
// ---------------------------------------------------------------------------

/// Читает историю чтения из `dir` (свежие сверху).
pub fn load_history_in(dir: &Path) -> Vec<HistoryEntry> {
    load_entries(dir, HISTORY_FILE)
}

/// Фиксирует посещение галереи в истории `dir`: запись переносится наверх
/// (или создаётся новой), список обрезается до [`HISTORY_LIMIT`].
///
/// Возвращает записанную запись (для тестов и diagnostics).
#[cfg(test)]
pub fn record_reading_in(
    dir: &Path,
    id: u64,
    title: &str,
    num_pages: u32,
    last_page: usize,
    thumbnail: Option<&str>,
    artists: Vec<crate::api::Tag>,
) -> std::io::Result<HistoryEntry> {
    record_history_entry(
        dir,
        HistoryEntry {
            id,
            title: title.to_owned(),
            num_pages,
            last_page,
            thumbnail: thumbnail.map(str::to_owned),
            artists,
            tags: None,
            updated_at: now_secs(),
        },
    )
}

fn record_history_entry(dir: &Path, mut entry: HistoryEntry) -> std::io::Result<HistoryEntry> {
    let _write = HISTORY_WRITES.lock().unwrap_or_else(|err| err.into_inner());
    let mut entries = load_history_in(dir);
    let id = entry.id;
    if let Some(previous) = entries.iter().find(|entry| entry.id == id) {
        if entry.thumbnail.is_none() {
            entry.thumbnail = previous.thumbnail.clone();
        }
        if entry.tags.is_none() {
            entry.tags = previous.tags.clone();
        }
    }
    entries.retain(|entry| entry.id != id);
    entries.insert(0, entry.clone());
    entries.truncate(HISTORY_LIMIT);
    save_history_in(dir, &entries)?;
    Ok(entry)
}

/// Записывает историю чтения в `dir`.
pub fn save_history_in(dir: &Path, entries: &[HistoryEntry]) -> std::io::Result<()> {
    save_entries(dir, HISTORY_FILE, entries)
}

/// Последняя посещённая страница галереи в `dir`, если история есть.
#[cfg(test)]
pub fn last_page_for_in(dir: &Path, id: u64) -> Option<usize> {
    load_history_in(dir)
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.last_page)
}

/// Последняя посещённая страница галереи (`data_dir`), если история есть.
pub fn last_page_for(id: u64) -> Option<usize> {
    let path = data_path(HISTORY_FILE)?;
    load_history_in(path.parent().expect("file has parent"))
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.last_page)
}

/// Фиксирует посещение галереи в истории чтения (`data_dir` проекта).
pub fn record_reading(entry: HistoryEntry) -> std::io::Result<()> {
    let dir = Settings::project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "каталог данных недоступен")
        })?;
    record_history_entry(&dir, entry)?;
    Ok(())
}

/// Читает историю чтения из `data_dir` проекта (свежие сверху).
pub fn load_history() -> Vec<HistoryEntry> {
    data_path(HISTORY_FILE).map_or_else(Vec::new, |path| {
        load_history_in(path.parent().expect("file has parent"))
    })
}

/// Читает закладки из `data_dir` проекта (свежие сверху).
pub fn load_bookmarks() -> Vec<BookmarkEntry> {
    data_path(BOOKMARKS_FILE).map_or_else(Vec::new, |path| {
        load_bookmarks_in(path.parent().expect("file has parent"))
    })
}

// ---------------------------------------------------------------------------
// Отслеживание авторов и групп (этап 9b)
// ---------------------------------------------------------------------------

/// Читает отслеживаемые теги из `dir` (свежие сверху — порядок записи).
pub fn load_followed_in(dir: &Path) -> Vec<FollowedEntry> {
    load_entries(dir, FOLLOWED_FILE)
}

/// Записывает отслеживаемые теги в `dir` атомарно.
pub fn save_followed_in(dir: &Path, entries: &[FollowedEntry]) -> std::io::Result<()> {
    save_entries(dir, FOLLOWED_FILE, entries)
}

/// Объединяет импортированные подписки с локальными по ID тега.
pub fn import_followed_in(dir: &Path, incoming: Vec<FollowedEntry>) -> std::io::Result<usize> {
    let mut existing = load_followed_in(dir);
    let mut ids: std::collections::HashSet<_> = existing.iter().map(|entry| entry.tag_id).collect();
    let mut imported = Vec::new();
    for entry in incoming {
        if ids.insert(entry.tag_id) {
            imported.push(entry);
        }
    }
    let count = imported.len();
    imported.append(&mut existing);
    save_followed_in(dir, &imported)?;
    Ok(count)
}

/// Импортирует подписки в основное локальное хранилище.
pub fn import_followed(entries: Vec<FollowedEntry>) -> std::io::Result<usize> {
    let dirs = Settings::project_dirs()
        .ok_or_else(|| std::io::Error::other("каталог данных недоступен"))?;
    import_followed_in(dirs.data_dir(), entries)
}

/// Импортирует закладки в основное локальное хранилище.
pub fn import_bookmarks(entries: Vec<BookmarkEntry>) -> std::io::Result<usize> {
    let dirs = Settings::project_dirs()
        .ok_or_else(|| std::io::Error::other("каталог данных недоступен"))?;
    import_bookmarks_in(dirs.data_dir(), entries)
}

/// Переключает отслеживание тега: добавляет (свежий в начало списка) или
/// удаляет по `tag_id`.
///
/// Возвращает новое состояние («отслеживается» или «снято»). Повторное
/// добавление уже отслеживаемого тега обновляет имя (дедупликация по id).
pub fn toggle_followed_in(
    dir: &Path,
    tag_id: u64,
    tag_type: &str,
    name: &str,
) -> std::io::Result<bool> {
    let mut entries = load_followed_in(dir);
    let followed = match entries.iter().position(|entry| entry.tag_id == tag_id) {
        Some(_) => {
            entries.retain(|entry| entry.tag_id != tag_id);
            false
        }
        None => {
            entries.insert(
                0,
                FollowedEntry {
                    tag_id,
                    tag_type: tag_type.to_string(),
                    name: name.to_string(),
                    filters: Some(Settings::load().filters),
                    snapshot: WorkSnapshot::default(),
                    added_at: now_secs(),
                },
            );
            true
        }
    };
    save_followed_in(dir, &entries)?;
    Ok(followed)
}

/// Снимает отслеживание тега по id в `dir` (нет записи — no-op).
pub fn remove_followed_in(dir: &Path, tag_id: u64) -> std::io::Result<()> {
    let mut entries = load_followed_in(dir);
    let len = entries.len();
    entries.retain(|entry| entry.tag_id != tag_id);
    if entries.len() == len {
        return Ok(());
    }
    save_followed_in(dir, &entries)
}

/// Переключает отслеживание тега в `data_dir` проекта. Возвращает новое
/// состояние («отслеживается» или «снято»).
pub fn toggle_followed(tag_id: u64, tag_type: &str, name: &str) -> std::io::Result<bool> {
    let dir = Settings::project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "каталог данных недоступен")
        })?;
    toggle_followed_in(&dir, tag_id, tag_type, name)
}

/// Снимает отслеживание тега по id из `data_dir` проекта (нет записи — no-op).
pub fn remove_followed(tag_id: u64) -> std::io::Result<()> {
    let dir = Settings::project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "каталог данных недоступен")
        })?;
    remove_followed_in(&dir, tag_id)
}

/// Записывает изменённый список атомарно.
pub fn save_followed(entries: &[FollowedEntry]) -> std::io::Result<()> {
    let dirs = Settings::project_dirs()
        .ok_or_else(|| std::io::Error::other("каталог данных недоступен"))?;
    save_followed_in(dirs.data_dir(), entries)
}

/// Читает отслеживаемые теги из `data_dir` проекта (свежие сверху).
pub fn load_followed() -> Vec<FollowedEntry> {
    data_path(FOLLOWED_FILE).map_or_else(Vec::new, |path| {
        load_followed_in(path.parent().expect("file has parent"))
    })
}

// ---------------------------------------------------------------------------
// Даты для UI
// ---------------------------------------------------------------------------

/// Форматирует unix-время как `ГГГГ-ММ-ДД` (UTC) — для списков избранного и
/// истории.
pub fn format_unix_date(secs: u64) -> String {
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Гражданская дата из числа дней с эпохи Unix (алгоритм Howard Hinnant's
/// `civil_from_days`; принимает также дни до эпохи Unix).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    if month <= 2 {
        (year + 1, month, day)
    } else {
        (year, month, day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каталог тестового хранилища (уникален на тест, чистый).
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nh-rs-store-{name}-{}-{}",
            std::process::id(),
            now_secs()
        ));
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    /// Закладки: круговой тест запись → чтение; toggle убирает запись.
    #[test]
    fn bookmark_roundtrip_and_toggle() {
        let dir = test_dir("bookmarks");
        assert!(load_bookmarks_in(&dir).is_empty());

        assert!(
            toggle_bookmark_in(
                &dir,
                42,
                "Gallery 42",
                10,
                Some("thumb.webp"),
                crate::api::mock::mock_gallery(42).artists()
            )
            .unwrap()
        );
        assert_eq!(
            load_bookmarks_in(&dir)[0].thumbnail.as_deref(),
            Some("thumb.webp")
        );
        assert!(toggle_bookmark_in(&dir, 7, "Gallery 7", 20, None, vec![]).unwrap());

        let entries = load_bookmarks_in(&dir);
        assert_eq!(
            entries.iter().find(|e| e.id == 42).unwrap().artists,
            crate::api::mock::mock_gallery(42).artists()
        );
        assert_eq!(entries.len(), 2);
        // Свежие сверху.
        assert_eq!(entries[0].id, 7);
        assert_eq!(entries[1].id, 42);
        assert_eq!(entries[0].title, "Gallery 7");
        assert_eq!(entries[0].num_pages, 20);

        // Повторное добавление той же галереи — удаление.
        assert!(!toggle_bookmark_in(&dir, 42, "Gallery 42", 10, None, vec![]).unwrap());
        let entries = load_bookmarks_in(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, 7);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bookmark_import_merges_and_deduplicates() {
        let dir = test_dir("bookmark-import");
        toggle_bookmark_in(&dir, 10, "Existing", 5, None, vec![]).unwrap();
        let incoming = vec![
            BookmarkEntry {
                id: 11,
                title: "Imported".into(),
                num_pages: 6,
                added_at: 1,
                thumbnail: None,
                artists: vec![],
                tags: None,
            },
            BookmarkEntry {
                id: 10,
                title: "Duplicate".into(),
                num_pages: 1,
                added_at: 2,
                thumbnail: None,
                artists: vec![],
                tags: None,
            },
        ];
        assert_eq!(import_bookmarks_in(&dir, incoming).unwrap(), 1);
        let saved = load_bookmarks_in(&dir);
        assert_eq!(
            saved.iter().map(|entry| entry.id).collect::<Vec<_>>(),
            vec![11, 10]
        );
        assert_eq!(saved[1].title, "Existing");
        std::fs::remove_dir_all(dir).ok();
    }

    /// История: лимит [`HISTORY_LIMIT`], свежие сверху, дедупликация по id.
    #[test]
    fn history_limit_dedup_and_order() {
        let dir = test_dir("history");
        for id in 0..(HISTORY_LIMIT as u64 + 5) {
            record_reading_in(&dir, id, &format!("Gallery {id}"), 10, 1, None, vec![]).unwrap();
        }
        let entries = load_history_in(&dir);
        assert_eq!(entries.len(), HISTORY_LIMIT);
        // Самая свежая запись (id = LIMIT+4) — первая; старые вытеснены.
        assert_eq!(entries[0].id, HISTORY_LIMIT as u64 + 4);
        assert!(!entries.iter().any(|entry| entry.id == 0));

        // Повторное посещение обновляет запись и поднимает наверх.
        record_reading_in(
            &dir,
            3,
            "Gallery 3",
            10,
            7,
            Some("galleries/3/thumb.jpg"),
            vec![],
        )
        .unwrap();
        let entries = load_history_in(&dir);
        assert_eq!(entries[0].id, 3);
        assert_eq!(entries[0].last_page, 7);
        assert_eq!(
            entries[0].thumbnail.as_deref(),
            Some("galleries/3/thumb.jpg")
        );
        assert!(entries[1].thumbnail.is_none());
        let updated = record_reading_in(&dir, 3, "Gallery 3", 10, 8, None, vec![]).unwrap();
        assert_eq!(updated.thumbnail, entries[0].thumbnail);
        assert!(entries.iter().filter(|entry| entry.id == 3).count() == 1);

        std::fs::remove_dir_all(&dir).ok();
    }

    /// Битый файл хранилища — пустой список без паники (ленивая десериализация).
    #[test]
    fn corrupt_file_falls_back_to_empty() {
        let dir = test_dir("corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(BOOKMARKS_FILE), b"{not json").unwrap();
        std::fs::write(dir.join(HISTORY_FILE), b"").unwrap();
        std::fs::write(dir.join(FOLLOWED_FILE), b"[broken").unwrap();
        assert!(load_bookmarks_in(&dir).is_empty());
        assert!(load_history_in(&dir).is_empty());
        assert!(load_followed_in(&dir).is_empty());
        // После битого файла запись работает (файл перезаписывается).
        assert!(toggle_bookmark_in(&dir, 1, "One", 1, None, vec![]).unwrap());
        assert_eq!(load_bookmarks_in(&dir).len(), 1);
        assert!(toggle_followed_in(&dir, 1, "artist", "Artist One").unwrap());
        assert_eq!(load_followed_in(&dir).len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `last_page_for` находит запись истории по id.
    #[test]
    fn last_page_lookup() {
        let dir = test_dir("last-page");
        record_reading_in(&dir, 1, "One", 10, 3, None, vec![]).unwrap();
        record_reading_in(&dir, 2, "Two", 20, 5, None, vec![]).unwrap();
        assert_eq!(last_page_for_in(&dir, 2), Some(5));
        assert_eq!(last_page_for_in(&dir, 1), Some(3));
        assert_eq!(last_page_for_in(&dir, 999), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Отслеживание: круговой тест toggle, дедупликация по tag_id, снятие.
    #[test]
    fn followed_toggle_dedup_and_remove() {
        let dir = test_dir("followed");
        assert!(load_followed_in(&dir).is_empty());

        // Добавление: свежие сверху.
        assert!(toggle_followed_in(&dir, 10, "artist", "Artist Ten").unwrap());
        assert!(toggle_followed_in(&dir, 20, "group", "Group Twenty").unwrap());
        let entries = load_followed_in(&dir);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].tag_id, 20);
        assert_eq!(entries[0].tag_type, "group");
        assert_eq!(entries[1].tag_id, 10);
        assert_eq!(entries[1].name, "Artist Ten");

        // Повторное добавление того же тега — снятие (дедупликация по id).
        assert!(!toggle_followed_in(&dir, 10, "artist", "Artist Ten").unwrap());
        let entries = load_followed_in(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].tag_id, 20);

        // Повторное добавление обновляет имя и не дублирует запись.
        assert!(toggle_followed_in(&dir, 10, "artist", "Artist Renamed").unwrap());
        let entries = load_followed_in(&dir);
        assert_eq!(entries.len(), 2);
        let renamed = entries
            .iter()
            .find(|e| e.tag_id == 10)
            .expect("запись есть");
        assert_eq!(renamed.name, "Artist Renamed");

        // Снятие по id: no-op для отсутствующего.
        remove_followed_in(&dir, 999).unwrap();
        remove_followed_in(&dir, 10).unwrap();
        let entries = load_followed_in(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].tag_id, 20);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn followed_import_merges_and_deduplicates() {
        let dir = test_dir("followed-import");
        toggle_followed_in(&dir, 10, "artist", "Existing").unwrap();
        let incoming = vec![
            FollowedEntry {
                tag_id: 11,
                tag_type: "group".into(),
                name: "Imported".into(),
                filters: None,
                snapshot: WorkSnapshot::default(),
                added_at: 2,
            },
            FollowedEntry {
                tag_id: 10,
                tag_type: "artist".into(),
                name: "Duplicate".into(),
                filters: None,
                snapshot: WorkSnapshot::default(),
                added_at: 3,
            },
        ];
        assert_eq!(import_followed_in(&dir, incoming).unwrap(), 1);
        let saved = load_followed_in(&dir);
        assert_eq!(
            saved.iter().map(|entry| entry.tag_id).collect::<Vec<_>>(),
            vec![11, 10]
        );
        assert_eq!(saved[1].name, "Existing");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn legacy_subscription_baseline_refresh_and_restart() {
        let dir = test_dir("subscription-snapshot");
        let mut entry: FollowedEntry =
            serde_json::from_str(r#"{"tag_id":42,"tag_type":"artist","name":"A","added_at":0}"#)
                .unwrap();
        entry.snapshot.apply([11, 12].into());
        assert!(entry.snapshot.unread.is_empty());
        entry.snapshot.apply([12, 13].into());
        entry.snapshot.apply([12, 13, 14].into());
        entry.snapshot.apply([12, 13, 14].into());
        save_followed_in(&dir, &[entry]).unwrap();
        let mut snapshot = load_followed_in(&dir).remove(0).snapshot;
        assert_eq!(snapshot.unread, [13, 14].into());
        snapshot.unread.clear();
        snapshot.apply([12, 14, 15].into());
        assert_eq!(snapshot.unread, [15].into());
        std::fs::remove_dir_all(dir).ok();
    }

    /// Формат даты: известные unix-время → `ГГГГ-ММ-ДД` (UTC).
    #[test]
    fn format_unix_date_known_values() {
        assert_eq!(format_unix_date(0), "1970-01-01");
        assert_eq!(format_unix_date(1_704_067_200), "2024-01-01");
        // Високосный год: 2024-02-29 (00:00:00 UTC = 1709164800).
        assert_eq!(format_unix_date(1_709_164_800), "2024-02-29");
        assert_eq!(format_unix_date(1_709_251_199), "2024-02-29");
        // Граница эпохи до 1970 (отрицательные дни) не паникует.
        assert_eq!(format_unix_date(86_399), "1970-01-01");
    }
}
