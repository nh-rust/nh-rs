//! Локальное хранилище закладок и истории чтения (этап 8a, §3 `AGENTS.md`
//! «закладки (избранное), история чтения»).
//!
//! Два JSON-файла в `ProjectDirs::data_dir()`:
//! - `bookmarks.json` — избранное: список [`BookmarkEntry`];
//! - `history.json` — история чтения: список [`HistoryEntry`] (не более
//!   [`HISTORY_LIMIT`] записей, свежие сверху).
//!
//! Запись атомарная (временный файл + rename, как `settings.toml`); битый или
//! недоступный файл считается пустым списком с `tracing::warn` — приложение
//! не должно падать из-за хранилища. Время — unix-секунды
//! ([`SystemTime`], без зависимости chrono).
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
    /// Время последнего обновления (unix-секунды).
    pub updated_at: u64,
}

/// Путь к файлу хранилища в `data_dir` проекта (`None` — каталоги недоступны).
fn data_path(file_name: &str) -> Option<PathBuf> {
    Settings::project_dirs().map(|dirs| dirs.data_dir().join(file_name))
}

/// Текущее время в unix-секундах (часы «уехали назад» — 0, без паники).
fn now_secs() -> u64 {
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

/// Переключает закладку: добавляет (свежую в начало списка) или удаляет по id.
///
/// Возвращает новое состояние («в избранном» или «убрана»). Повторное
/// добавление уже существующей галереи обновляет название и число страниц.
pub fn toggle_bookmark_in(
    dir: &Path,
    id: u64,
    title: &str,
    num_pages: u32,
) -> std::io::Result<bool> {
    let mut entries = load_bookmarks_in(dir);
    let position = entries.iter().position(|entry| entry.id == id);
    let bookmarked = match position {
        Some(_) => {
            entries.retain(|entry| entry.id != id);
            false
        }
        None => {
            entries.insert(
                0,
                BookmarkEntry {
                    id,
                    title: title.to_string(),
                    num_pages,
                    added_at: now_secs(),
                },
            );
            true
        }
    };
    save_bookmarks_in(dir, &entries)?;
    Ok(bookmarked)
}

/// Удаляет закладку по id в `dir` (нет записи — no-op).
pub fn remove_bookmark_in(dir: &Path, id: u64) -> std::io::Result<()> {
    let mut entries = load_bookmarks_in(dir);
    let len = entries.len();
    entries.retain(|entry| entry.id != id);
    if entries.len() == len {
        return Ok(());
    }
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
pub fn toggle_bookmark(id: u64, title: &str, num_pages: u32) -> std::io::Result<bool> {
    let dir = Settings::project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "каталог данных недоступен")
        })?;
    toggle_bookmark_in(&dir, id, title, num_pages)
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
pub fn record_reading_in(
    dir: &Path,
    id: u64,
    title: &str,
    num_pages: u32,
    last_page: usize,
) -> std::io::Result<HistoryEntry> {
    let mut entries = load_history_in(dir);
    entries.retain(|entry| entry.id != id);
    let entry = HistoryEntry {
        id,
        title: title.to_string(),
        num_pages,
        last_page,
        updated_at: now_secs(),
    };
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
pub fn record_reading(
    id: u64,
    title: &str,
    num_pages: u32,
    last_page: usize,
) -> std::io::Result<()> {
    let dir = Settings::project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "каталог данных недоступен")
        })?;
    record_reading_in(&dir, id, title, num_pages, last_page)?;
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
// Даты для UI
// ---------------------------------------------------------------------------

/// Форматирует unix-время как `ГГГГ-ММ-ДД` (UTC) — для списков избранного и
/// истории. Полноценной даты-библиотеки в зависимостях нет (§4: без chrono).
pub fn format_unix_date(secs: u64) -> String {
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Гражданская дата из числа дней с эпохи Unix (алгоритм Howard Hinnant's
/// `civil_from_days`; диапазон дат — любой положительный, переполнения нет).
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

        assert!(toggle_bookmark_in(&dir, 42, "Gallery 42", 10).unwrap());
        assert!(toggle_bookmark_in(&dir, 7, "Gallery 7", 20).unwrap());

        let entries = load_bookmarks_in(&dir);
        assert_eq!(entries.len(), 2);
        // Свежие сверху.
        assert_eq!(entries[0].id, 7);
        assert_eq!(entries[1].id, 42);
        assert_eq!(entries[0].title, "Gallery 7");
        assert_eq!(entries[0].num_pages, 20);

        // Повторное добавление той же галереи — удаление.
        assert!(!toggle_bookmark_in(&dir, 42, "Gallery 42", 10).unwrap());
        let entries = load_bookmarks_in(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, 7);

        std::fs::remove_dir_all(&dir).ok();
    }

    /// История: лимит [`HISTORY_LIMIT`], свежие сверху, дедупликация по id.
    #[test]
    fn history_limit_dedup_and_order() {
        let dir = test_dir("history");
        for id in 0..(HISTORY_LIMIT as u64 + 5) {
            record_reading_in(&dir, id, &format!("Gallery {id}"), 10, 1).unwrap();
        }
        let entries = load_history_in(&dir);
        assert_eq!(entries.len(), HISTORY_LIMIT);
        // Самая свежая запись (id = LIMIT+4) — первая; старые вытеснены.
        assert_eq!(entries[0].id, HISTORY_LIMIT as u64 + 4);
        assert!(!entries.iter().any(|entry| entry.id == 0));

        // Повторное посещение обновляет запись и поднимает наверх.
        record_reading_in(&dir, 3, "Gallery 3", 10, 7).unwrap();
        let entries = load_history_in(&dir);
        assert_eq!(entries[0].id, 3);
        assert_eq!(entries[0].last_page, 7);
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
        assert!(load_bookmarks_in(&dir).is_empty());
        assert!(load_history_in(&dir).is_empty());
        // После битого файла запись работает (файл перезаписывается).
        assert!(toggle_bookmark_in(&dir, 1, "One", 1).unwrap());
        assert_eq!(load_bookmarks_in(&dir).len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `last_page_for` находит запись истории по id.
    #[test]
    fn last_page_lookup() {
        let dir = test_dir("last-page");
        record_reading_in(&dir, 1, "One", 10, 3).unwrap();
        record_reading_in(&dir, 2, "Two", 20, 5).unwrap();
        assert_eq!(last_page_for_in(&dir, 2), Some(5));
        assert_eq!(last_page_for_in(&dir, 1), Some(3));
        assert_eq!(last_page_for_in(&dir, 999), None);
        std::fs::remove_dir_all(&dir).ok();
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
