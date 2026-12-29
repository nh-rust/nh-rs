//! Экспорт галерей в CBZ (этап 9a, §3 `AGENTS.md`: «выгрузка манги (архив
//! или торрент), пакетный экспорт»).
//!
//! CBZ — ZIP-архив страниц (Comic Book ZIP). Торрент не реализуется: в API
//! nhentai v2 нет торрент-эндпоинта (§2.2 `AGENTS.md`) — «архив или торрент»
//! сводится к архиву.
//!
//! Модуль — конструктор архива и безопасные имена:
//!
//! - [`sanitize_stem`] — безопасный стем имени файла из названия галереи;
//! - [`entry_name`] — имя записи в архиве (`{number:03}.{ext}`);
//! - [`CbzBuilder`] — инкрементальный ZIP-писатель
//!   (`CompressionMethod::Stored`: страницы — уже сжатые изображения,
//!   пережатие бессмысленно и замедляет экспорт); временный файл + rename
//!   (атомарность, как `store.rs` и `settings.toml`);
//! - [`ExportError`] — ошибки с пользовательским сообщением.
//!
//! Байты страниц берутся через [`ImageLoader::load_raw`](crate::images::ImageLoader::load_raw)
//! (`crate::images::ImageLoader`) — диск → сеть, оригинальное качество, без
//! декодирования. Цикл выгрузки находится в UI: Details — одна галерея,
//! Папку назначения выбирает пользователь.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Максимальная длина стема имени файла (символы): запас для файловых систем
/// (у большинства лимит компонента — 255 байт, юникодные названия длиннее).
const MAX_STEM_LEN: usize = 80;

/// Символы, запрещённые в именах файлов Windows (и `/`, `\` везде):
/// заменяются на `_`.
const FORBIDDEN_CHARS: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Ошибка экспорта CBZ.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// Проверка сообщения старого экспорта без выбора папки.
    #[cfg(test)]
    #[error("каталог загрузок недоступен")]
    NoDownloadDir,
    /// Не удалось создать или записать файл.
    #[error("не удалось записать файл: {0}")]
    Io(#[source] std::io::Error),
    /// Не удалось собрать ZIP-архив.
    #[error("не удалось собрать архив: {0}")]
    Zip(#[source] zip::result::ZipError),
    /// Конструктор уже закрыт (добавление страницы после `finish`).
    #[error("конструктор архива уже закрыт")]
    Closed,
}

impl ExportError {
    /// Сообщение для пользователя (без технических деталей, §15 `AGENTS.md`).
    pub fn user_message_key(&self) -> &'static str {
        match self {
            #[cfg(test)]
            Self::NoDownloadDir => "Каталог загрузок недоступен",
            Self::Io(_) | Self::Zip(_) | Self::Closed => "Не удалось сохранить архив",
        }
    }
}

/// Строит безопасный стем имени файла из названия галереи (этап 9a).
///
/// Запрещённые символы и управляющие символы заменяются на `_`; хвостовые
/// пробелы, подчёркивания и точки обрезаются (Windows запрещает имена с
/// хвостовой точкой); длина ограничена [`MAX_STEM_LEN`]. Если результат пуст
/// — запасной `gallery-{id}`.
pub fn sanitize_stem(title: &str, id: u64) -> String {
    let mut cleaned = String::new();
    for ch in title.chars() {
        if cleaned.chars().count() >= MAX_STEM_LEN {
            break;
        }
        if FORBIDDEN_CHARS.contains(&ch) || ch.is_control() {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    let trimmed = cleaned.trim().trim_end_matches(['_', '.']);
    if trimmed.is_empty() {
        format!("gallery-{id}")
    } else {
        trimmed.to_string()
    }
}

/// Имя записи в архиве: `{number:03}.{ext}`. Расширение берётся из пути
/// страницы ([`PageInfo::path`](crate::api::models::PageInfo)); без расширения
/// — `jpg` (дефолтный формат CDN, §2.3).
pub fn entry_name(number: u32, path: &str) -> String {
    let ext = Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("jpg");
    format!("{number:03}.{ext}")
}

/// Инкрементальный писатель CBZ: архив открывается один раз, страницы
/// добавляются по одной, затем [`finish`](Self::finish) фиксирует архив
/// (атомарный rename временного файла).
///
/// При drop временный файл удаляется, если архив не был зафиксирован:
/// незавершённый или прерванный экспорт не оставляет мусора.
pub struct CbzBuilder {
    writer: Option<zip::ZipWriter<std::fs::File>>,
    tmp_path: PathBuf,
    final_path: PathBuf,
}

impl CbzBuilder {
    /// Создаёт архив в `dir` со стемом `stem`: временный файл и будущий
    /// финальный путь `{stem}.cbz`. Каталог создаётся при необходимости.
    pub fn create(dir: &Path, stem: &str) -> Result<Self, ExportError> {
        std::fs::create_dir_all(dir).map_err(ExportError::Io)?;
        let final_path = dir.join(format!("{stem}.cbz"));
        // Временный файл: pid + время — уникален между запусками.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let tmp_path = dir.join(format!(".{stem}.{}-{nanos}.cbz.tmp", std::process::id()));
        let file = std::fs::File::create(&tmp_path).map_err(ExportError::Io)?;
        Ok(Self {
            writer: Some(zip::ZipWriter::new(file)),
            tmp_path,
            final_path,
        })
    }

    /// Добавляет страницу в архив: имя записи — [`entry_name`], сжатие —
    /// `Stored` (страницы — уже сжатые изображения).
    pub fn push_page(&mut self, number: u32, path: &str, bytes: &[u8]) -> Result<(), ExportError> {
        let writer = self.writer.as_mut().ok_or(ExportError::Closed)?;
        let name = entry_name(number, path);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file(name, options).map_err(ExportError::Zip)?;
        writer.write_all(bytes).map_err(ExportError::Io)
    }

    /// Фиксирует архив: записывает центральный каталог и атомарно переименовывает
    /// временный файл в `{stem}.cbz`. Возвращает путь к архиву.
    ///
    /// После `finish` конструктор закрыт: [`push_page`](Self::push_page) и
    /// повторный `finish` дают [`ExportError::Closed`].
    pub fn finish(&mut self) -> Result<PathBuf, ExportError> {
        let writer = self.writer.take().ok_or(ExportError::Closed)?;
        writer.finish().map_err(ExportError::Zip)?;
        std::fs::rename(&self.tmp_path, &self.final_path).map_err(ExportError::Io)?;
        Ok(self.final_path.clone())
    }
}

impl Drop for CbzBuilder {
    fn drop(&mut self) {
        // Архив не зафиксирован (ошибка или прерванный экспорт) — временный
        // файл удаляется. После успешного `finish` его уже нет: no-op.
        std::fs::remove_file(&self.tmp_path).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// Каталог тестовых экспортов (уникален на тест).
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nh-rs-export-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    /// Запрещённые символы и управляющие заменяются на `_`; хвостовые
    /// пробелы/точки/подчёркивания обрезаются.
    #[test]
    fn sanitize_stem_replaces_forbidden_chars() {
        assert_eq!(
            sanitize_stem("a/b\\c:d*e?f\"g<h>i|j", 1),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_stem("  spaces  ", 1), "spaces");
        assert_eq!(sanitize_stem("dots...", 1), "dots");
        assert_eq!(sanitize_stem("tail___", 1), "tail");
        // Управляющий символ — тоже на `_`.
        assert_eq!(sanitize_stem("ctrl\u{1}char", 1), "ctrl_char");
    }

    /// Пустое или состоящее из запрещённых названий — запасной стем.
    #[test]
    fn sanitize_stem_fallback() {
        assert_eq!(sanitize_stem("", 42), "gallery-42");
        assert_eq!(sanitize_stem("///", 7), "gallery-7");
        assert_eq!(sanitize_stem("   ", 9), "gallery-9");
    }

    /// Длина стема ограничена [`MAX_STEM_LEN`].
    #[test]
    fn sanitize_stem_length_cap() {
        let long = "x".repeat(500);
        let stem = sanitize_stem(&long, 1);
        assert!(
            stem.chars().count() <= MAX_STEM_LEN,
            "stem len = {}",
            stem.chars().count()
        );
    }

    /// Имя записи: номер с дополнением до трёх цифр + расширение из пути
    /// страницы.
    #[test]
    fn entry_name_format() {
        assert_eq!(entry_name(1, "galleries/000001/1.png"), "001.png");
        assert_eq!(entry_name(12, "galleries/000001/12.jpg"), "012.jpg");
        assert_eq!(entry_name(300, "galleries/000001/300.webp"), "300.webp");
        // Без расширения — дефолтный `jpg`.
        assert_eq!(entry_name(3, "galleries/000001/3"), "003.jpg");
    }

    /// Круговой тест: запись → чтение ZIP (имена, байты, `Stored`).
    #[test]
    fn cbz_roundtrip() {
        let dir = test_dir("roundtrip");
        let pages: Vec<(u32, String, Vec<u8>)> = vec![
            (1, "galleries/1/1.jpg".into(), b"page-one-bytes".to_vec()),
            (2, "galleries/1/2.png".into(), b"page-two-bytes".to_vec()),
            (3, "galleries/1/3.gif".into(), b"page-three-bytes".to_vec()),
        ];

        let path = {
            let mut builder = CbzBuilder::create(&dir, "test-gallery").expect("create");
            for (number, path, bytes) in &pages {
                builder.push_page(*number, path, bytes).expect("push page");
            }
            builder.finish().expect("finish")
        };
        assert_eq!(path, dir.join("test-gallery.cbz"));

        let file = std::fs::File::open(&path).expect("open cbz");
        let mut archive = zip::ZipArchive::new(file).expect("read archive");
        assert_eq!(archive.len(), pages.len());
        for (index, (number, path, bytes)) in pages.iter().enumerate() {
            let expected_name = entry_name(*number, path);
            let mut entry = archive.by_index(index).expect("open entry");
            assert_eq!(entry.name().expect("entry name"), expected_name);
            assert_eq!(
                entry.compression(),
                zip::CompressionMethod::Stored,
                "страницы не пережимаются (Stored)"
            );
            let mut actual = Vec::new();
            entry.read_to_end(&mut actual).expect("read entry");
            assert_eq!(actual, *bytes);
        }

        std::fs::remove_dir_all(&dir).ok();
    }

    /// После `finish` временных файлов не осталось; существующий архив
    /// перезаписывается (атомарный rename).
    #[test]
    fn cbz_replaces_existing_and_leaves_no_tmp() {
        let dir = test_dir("replace");
        let final_path = dir.join("gallery.cbz");

        // Предварительно создаём «старый» архив-заглушку.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&final_path, b"old").unwrap();

        let mut builder = CbzBuilder::create(&dir, "gallery").expect("create");
        builder
            .push_page(1, "galleries/1/1.jpg", b"bytes")
            .expect("push");
        let path = builder.finish().expect("finish");
        assert_eq!(path, final_path);

        // В каталоге — только финальный файл, временных нет.
        let entries: Vec<_> = std::fs::read_dir(&dir)
            .expect("read dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("gallery.cbz")]);
        assert_ne!(std::fs::read(&final_path).unwrap(), b"old");

        std::fs::remove_dir_all(&dir).ok();
    }

    /// Прерванный экспорт (drop без `finish`) не оставляет временный файл.
    #[test]
    fn cbz_drop_cleans_tmp() {
        let dir = test_dir("drop");
        let tmp_path = {
            let builder = CbzBuilder::create(&dir, "aborted").expect("create");
            // Запоминаем имя временного файла до drop.
            let entries: Vec<_> = std::fs::read_dir(&dir)
                .expect("read dir")
                .map(|entry| entry.expect("entry").file_name())
                .collect();
            assert_eq!(entries.len(), 1, "временный файл создан");
            let name = entries[0].clone();
            drop(builder);
            name
        };
        assert!(
            !dir.join(tmp_path).exists(),
            "временный файл удалён после drop"
        );
        assert!(
            !dir.join("aborted.cbz").exists(),
            "финальный файл не создан"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// После `finish` конструктор закрыт: `push_page` и повторный `finish`
    /// дают [`ExportError::Closed`].
    #[test]
    fn closed_after_finish() {
        let dir = test_dir("closed");
        let mut builder = CbzBuilder::create(&dir, "closed").expect("create");
        builder
            .push_page(1, "galleries/1/1.jpg", b"bytes")
            .expect("push");
        builder.finish().expect("finish");
        assert!(matches!(
            builder.push_page(2, "galleries/1/2.jpg", b"bytes"),
            Err(ExportError::Closed)
        ));
        assert!(matches!(builder.finish(), Err(ExportError::Closed)));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Пустая галерея: архив валиден, записей нет.
    #[test]
    fn cbz_empty_archive() {
        let dir = test_dir("empty");
        let mut builder = CbzBuilder::create(&dir, "empty").expect("create");
        let path = builder.finish().expect("finish");
        let file = std::fs::File::open(path).expect("open");
        let archive = zip::ZipArchive::new(file).expect("read");
        assert_eq!(archive.len(), 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Сообщения для пользователя без технических деталей.
    #[test]
    fn error_messages() {
        assert_eq!(
            ExportError::NoDownloadDir.user_message_key(),
            "Каталог загрузок недоступен"
        );
        let io_err = ExportError::Io(std::io::Error::other("detail"));
        assert_eq!(io_err.user_message_key(), "Не удалось сохранить архив");
    }
}
