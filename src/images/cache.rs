//! Двухуровневый кэш изображений (§8 `AGENTS.md`).
//!
//! - **Память** — [`MemoryCache`]: поиск по URL через `moka`, очередь
//!   вставки ограничивает одновременно байты и число записей.
//!   Хранит декодированные изображения (повторный показ страницы не
//!   декодирует заново).
//! - **Диск** — [`DiskCache`]: байты в `ProjectDirs::cache_dir()`, имя
//!   файла — SHA-256 от URL (§8: «имя файла — хеш URL **без** секретов и
//!   токенов»; URL страниц CDN статические и не токенизированы, §2.3).
//!   Запись атомарная: временный файл → `rename`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

use sha2::{Digest, Sha256};

/// Размер одной записи кэша: заголовок учёма (ключ + размеры) — консервативная
/// оценка, чтобы суммарный лимит не занижался.
const ENTRY_OVERHEAD: u64 = 128;
const MAX_ENTRIES: usize = 16_384;

/// Декодированное изображение для кэша: `RenderImage` + размеры.
///
/// Размеры нужны ридеру для высоты плейсхолдера, когда API не прислал
/// `width`/`height` страницы.
#[derive(Debug, Clone)]
pub struct DecodedImage {
    /// Готовое к отрисовке изображение (BGRA, §8).
    pub image: Arc<gpui::RenderImage>,
    /// Ширина в пикселях (после даунскейла).
    pub width: u32,
    /// Высота в пикселях (после даунскейла).
    pub height: u32,
}

impl DecodedImage {
    /// Приблизительный размер записи в байтах (пиксели BGRA + учёт).
    pub fn byte_size(&self) -> u64 {
        let pixels = self
            .image
            .as_bytes(0)
            .map(|bytes| bytes.len() as u64)
            .unwrap_or(u64::from(self.width) * u64::from(self.height) * 4);
        pixels + ENTRY_OVERHEAD
    }
}

/// Кэш в памяти: `moka` + байтовый лимит с вытеснением старейших записей.
///
/// Потокобезопасен (`moka::sync` + мьютекс на учёте байт и порядке вставки);
/// используется из фоновых задач загрузки (§7).
#[derive(Debug)]
pub struct MemoryCache {
    // Очередь отложенных операций Moka не должна удерживать пиксели после вытеснения.
    inner: moka::sync::Cache<String, Weak<DecodedImage>>,
    limit: u64,
    fifo: Mutex<ImageQueue>,
}

#[derive(Debug, Default)]
struct ImageQueue {
    entries: VecDeque<(String, Arc<DecodedImage>)>,
    bytes: u64,
}

impl MemoryCache {
    /// Создаёт кэш с лимитом `limit_bytes`.
    pub fn new(limit_bytes: u64) -> Self {
        Self {
            inner: moka::sync::Cache::builder().build(),
            limit: limit_bytes,
            fifo: Mutex::default(),
        }
    }

    /// Лимит кэша в байтах.
    #[cfg(test)]
    pub fn limit(&self) -> u64 {
        self.limit
    }

    /// Суммарный размер записей в байтах.
    #[cfg(test)]
    pub fn cached_bytes(&self) -> u64 {
        self.fifo.lock().unwrap_or_else(|e| e.into_inner()).bytes
    }

    /// Число записей в кэше.
    ///
    /// Считаем по очереди вставки, а не по
    /// `moka::entry_count()`: счётчик moka обновляется фоновой задачей
    /// (eventual), сразу после `insert` может показывать устаревшее.
    #[cfg(test)]
    pub fn len(&self) -> u64 {
        self.fifo
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .entries
            .len() as u64
    }

    /// Пуст ли кэш.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Достаёт запись по ключу (URL).
    pub fn get(&self, key: &str) -> Option<Arc<DecodedImage>> {
        self.inner.get(key)?.upgrade()
    }

    /// Удаляет изображения и одновременно сбрасывает учёт памяти и порядок вытеснения.
    pub(super) fn clear(&self) {
        let mut fifo = self.fifo.lock().unwrap_or_else(|e| e.into_inner());
        self.inner.invalidate_all();
        fifo.entries.clear();
        fifo.bytes = 0;
    }

    /// Кладёт запись; при превышении лимита вытесняет старейшие.
    ///
    /// Повторная вставка того же ключа заменяет запись (стара вычитается).
    /// Запись больше лимита не кэшируется вовсе (иначе лимит недостижим).
    pub fn insert(&self, key: String, value: Arc<DecodedImage>) {
        let size = value.byte_size();
        if size > self.limit {
            return;
        }

        let mut fifo = self.fifo.lock().unwrap_or_else(|e| e.into_inner());
        if self.inner.contains_key(&key)
            && let Some(index) = fifo.entries.iter().position(|(url, _)| url == &key)
            && let Some((_, old)) = fifo.entries.remove(index)
        {
            fifo.bytes -= old.byte_size();
        }
        while fifo.bytes > self.limit - size || fifo.entries.len() >= MAX_ENTRIES {
            let Some((evicted, old)) = fifo.entries.pop_front() else {
                break;
            };
            self.inner.invalidate(&evicted);
            fifo.bytes -= old.byte_size();
        }
        self.inner.insert(key.clone(), Arc::downgrade(&value));
        fifo.entries.push_back((key, value));
        fifo.bytes += size;
    }
}

/// Дисковый кэш: байты изображений в каталоге проекта (§8).
///
/// Имя файла — hex SHA-256 от URL: в имени нет ни URL, ни секретов.
#[derive(Debug)]
pub struct DiskCache {
    dir: PathBuf,
}

impl DiskCache {
    /// Создаёт кэш в каталоге `dir` (создаёт каталог при необходимости).
    pub fn new(dir: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    /// Путь файла кэша для URL: `<dir>/<sha256-hex(url)>`.
    pub fn path_for(&self, url: &str) -> PathBuf {
        self.dir.join(cache_file_name(url))
    }

    /// Читает байты из кэша; `None` — записи нет или запись побита.
    pub fn get(&self, url: &str) -> Option<Vec<u8>> {
        super::limits::read_file(&self.path_for(url)).ok()
    }

    /// Удаляет только файлы с именами ключей кэша. Пропускает временные файлы
    /// активных загрузок, ссылки, подкаталоги и пользовательские файлы.
    pub(super) fn clear(&self) -> std::io::Result<()> {
        let files = match std::fs::read_dir(&self.dir) {
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            result => result?,
        };
        for entry in files {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.len() == 64
                && name.bytes().all(|b| b.is_ascii_hexdigit())
                && entry.file_type()?.is_file()
                && let Err(err) = std::fs::remove_file(entry.path())
                && err.kind() != std::io::ErrorKind::NotFound
            {
                return Err(err);
            }
        }
        Ok(())
    }

    /// Атомарно кладёт байты: временный файл в том же каталоге → `rename`.
    ///
    /// Побитый временный файл не затирает валидную запись (rename не
    /// выполнен). Ошибка записи не критична для загрузки — вызывающий
    /// код игнорирует результат.
    pub fn put(&self, url: &str, bytes: &[u8]) -> std::io::Result<()> {
        let final_path = self.path_for(url);
        let tmp_path = self.dir.join(format!(
            "{}.{}.tmp",
            cache_file_name(url),
            std::process::id()
        ));
        std::fs::write(&tmp_path, bytes)?;
        match std::fs::rename(&tmp_path, &final_path) {
            Ok(()) => Ok(()),
            Err(err) => {
                // Не удалось заменить — убираем временный файл.
                let _ = std::fs::remove_file(&tmp_path);
                Err(err)
            }
        }
    }
}

/// Имя файла кэша: hex SHA-256 от URL (§8: хеш без секретов и токенов).
fn cache_file_name(url: &str) -> String {
    let digest = Sha256::digest(url.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Frame, ImageBuffer, Rgba};

    /// Тестовое декодированное изображение заданного размера.
    fn decoded(width: u32, height: u32) -> Arc<DecodedImage> {
        let buffer = ImageBuffer::from_pixel(width, height, Rgba([0u8; 4]));
        let frame = Frame::new(buffer);
        let image = Arc::new(gpui::RenderImage::new(vec![frame]));
        Arc::new(DecodedImage {
            image,
            width,
            height,
        })
    }

    /// Круговой тест: insert → get возвращает ту же запись.
    #[test]
    fn memory_cache_roundtrip() {
        let cache = MemoryCache::new(1024 * 1024);
        let value = decoded(10, 10);
        cache.insert("https://example.invalid/a.png".into(), value.clone());
        let got = cache.get("https://example.invalid/a.png").expect("entry");
        assert_eq!(got.width, 10);
        assert!(cache.cached_bytes() > 0);
        assert!(!cache.is_empty());
    }

    /// Превышение лимита вытесняет старейшую запись, свежая остаётся.
    #[test]
    fn memory_cache_evicts_oldest_over_limit() {
        // Лимит — примерно две записи 100×100 (40 000 байт пикселей каждая).
        let cache = MemoryCache::new(90_000);
        let first = decoded(100, 100);
        let second = decoded(100, 100);
        let third = decoded(100, 100);
        cache.insert("a".into(), first);
        cache.insert("b".into(), second);
        assert!(cache.get("a").is_some());
        assert!(cache.get("b").is_some());

        // Третья запись не влезает — вытесняется старейшая («a»).
        cache.insert("c".into(), third);
        assert!(cache.get("a").is_none(), "старейшая запись вытеснена");
        assert!(cache.get("c").is_some(), "свежая запись осталась");
        assert!(cache.cached_bytes() <= cache.limit());
    }

    /// Повторная вставка того же ключа заменяет запись, а не удваивает размер.
    #[test]
    fn memory_cache_replace_does_not_double_count() {
        let cache = MemoryCache::new(1024 * 1024);
        cache.insert("k".into(), decoded(50, 50));
        let before = cache.cached_bytes();
        cache.insert("k".into(), decoded(50, 50));
        assert_eq!(cache.cached_bytes(), before);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn eviction_replacement_and_clear_release_pixels_without_maintenance() {
        let cache = MemoryCache::new(1024);
        let first = decoded(12, 12);
        let old = Arc::downgrade(&first);
        cache.insert("a".into(), first);
        cache.insert("a".into(), decoded(10, 10));
        assert!(old.upgrade().is_none());
        let second = Arc::downgrade(&cache.get("a").unwrap());
        cache.insert("b".into(), decoded(10, 10));
        assert!(second.upgrade().is_none());
        let last = Arc::downgrade(&cache.get("b").unwrap());
        cache.clear();
        assert!(last.upgrade().is_none());
        assert!(cache.get("b").is_none());
        assert_eq!(cache.cached_bytes(), 0);
    }

    #[test]
    fn small_entries_respect_count_and_byte_limits_together() {
        let value = decoded(1, 1);
        let cache = MemoryCache::new(16 * 1024 * 1024);
        for i in 0..=MAX_ENTRIES {
            cache.insert(i.to_string(), value.clone());
        }
        assert_eq!(cache.len(), MAX_ENTRIES as u64);
        assert_eq!(cache.cached_bytes(), cache.len() * value.byte_size());
        assert!(cache.get("0").is_none());
        assert!(cache.get(&MAX_ENTRIES.to_string()).is_some());
    }

    /// Дисковый кэш: put → get; имя файла — хеш URL, без секретов в имени.
    #[test]
    fn disk_cache_roundtrip_and_hashed_names() {
        let dir = std::env::temp_dir().join(format!("nh-rs-diskcache-{}", std::process::id()));
        let cache = DiskCache::new(dir.clone()).expect("create dir");

        let url = "https://i1.nhentai.net/galleries/000001/1.jpg";
        let bytes = b"fixture-image-bytes";
        cache.put(url, bytes).expect("put");
        assert_eq!(cache.get(url).as_deref(), Some(&bytes[..]));

        // Имя файла — SHA-256 hex (64 символа), URL в имени нет.
        let path = cache.path_for(url);
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(name.len(), 64, "hex SHA-256");
        assert!(name.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!name.contains("nhentai"), "URL не попадает в имя файла");

        // Разные URL — разные имена; тот же URL — то же имя.
        let other = cache.path_for("https://i2.nhentai.net/galleries/000001/2.jpg");
        assert_ne!(path, other);
        assert_eq!(path, cache.path_for(url));

        std::fs::remove_dir_all(&dir).ok();
    }

    /// `put` перезаписывает существующую запись атомарно (rename).
    #[test]
    fn disk_cache_put_overwrites() {
        let dir = std::env::temp_dir().join(format!("nh-rs-diskcache2-{}", std::process::id()));
        let cache = DiskCache::new(dir.clone()).expect("create dir");
        let url = "https://i1.nhentai.net/overwrite.png";
        cache.put(url, b"first").expect("put 1");
        cache.put(url, b"second-longer").expect("put 2");
        assert_eq!(cache.get(url).as_deref(), Some(&b"second-longer"[..]));
        // Временных файлов не осталось.
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "tmp"))
            .collect();
        assert!(leftovers.is_empty(), "временные файлы убраны");
        std::fs::remove_dir_all(&dir).ok();
    }
}
