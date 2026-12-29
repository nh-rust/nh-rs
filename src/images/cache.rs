//! Двухуровневый кэш изображений (§8 `AGENTS.md`).
//!
//! - **Память** — [`MemoryCache`]: `moka` с лимитом **по байтам** (moka
//!   ограничивает число записей, байтовый лимит ведёт обёртка: счётчик
//!   байт + очередь вставки, вытеснение старейших записей при превышении).
//!   Хранит декодированные изображения (повторный показ страницы не
//!   декодирует заново).
//! - **Диск** — [`DiskCache`]: байты в `ProjectDirs::cache_dir()`, имя
//!   файла — SHA-256 от URL (§8: «имя файла — хеш URL **без** секретов и
//!   токенов»; URL страниц CDN статические и не токенизированы, §2.3).
//!   Запись атомарная: временный файл → `rename`.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

/// Размер одной записи кэша: заголовок учёма (ключ + размеры) — консервативная
/// оценка, чтобы суммарный лимит не занижался.
const ENTRY_OVERHEAD: u64 = 128;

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
    inner: moka::sync::Cache<String, Arc<DecodedImage>>,
    limit: u64,
    bytes: AtomicU64,
    /// Очередь ключей в порядке вставки (для вытеснения старейших).
    order: Mutex<VecDeque<String>>,
    /// Размеры записей по ключам (нужны при вытеснении).
    sizes: Mutex<HashMap<String, u64>>,
}

impl MemoryCache {
    /// Создаёт кэш с лимитом `limit_bytes`.
    pub fn new(limit_bytes: u64) -> Self {
        // moka ограничивает число записей; байтовый лимит — наш (см. модуль).
        // Потолок записей щедрый, чтобы вытесняло именно по байтам.
        let inner = moka::sync::Cache::builder().max_capacity(16_384).build();
        Self {
            inner,
            limit: limit_bytes,
            bytes: AtomicU64::new(0),
            order: Mutex::new(VecDeque::new()),
            sizes: Mutex::new(HashMap::new()),
        }
    }

    /// Лимит кэша в байтах.
    pub fn limit(&self) -> u64 {
        self.limit
    }

    /// Суммарный размер записей в байтах.
    pub fn cached_bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    /// Число записей в кэше.
    ///
    /// Считаем по собственному учёту (`sizes`), а не по
    /// `moka::entry_count()`: счётчик moka обновляется фоновой задачей
    /// (eventual), сразу после `insert` может показывать устаревшее.
    pub fn len(&self) -> u64 {
        self.sizes
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .len() as u64
    }

    /// Пуст ли кэш.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Достаёт запись по ключу (URL).
    pub fn get(&self, key: &str) -> Option<Arc<DecodedImage>> {
        self.inner.get(key)
    }

    /// Удаляет изображения и одновременно сбрасывает учёт памяти и порядок вытеснения.
    pub(super) fn clear(&self) {
        let mut order = self.order.lock().unwrap_or_else(|e| e.into_inner());
        let mut sizes = self.sizes.lock().unwrap_or_else(|e| e.into_inner());
        self.inner.invalidate_all();
        order.clear();
        sizes.clear();
        self.bytes.store(0, Ordering::Relaxed);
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

        let mut order = self.order.lock().unwrap_or_else(|err| err.into_inner());
        let mut sizes = self.sizes.lock().unwrap_or_else(|err| err.into_inner());

        // Замена существующей записи: вычитаем старый размер и убираем
        // устаревшее вхождение из очереди порядка (иначе дубликаты).
        if sizes.contains_key(&key) {
            order.retain(|existing| existing != &key);
            if let Some(old) = sizes.insert(key.clone(), size) {
                self.bytes.fetch_sub(old, Ordering::Relaxed);
            }
        } else {
            sizes.insert(key.clone(), size);
        }
        order.push_back(key.clone());
        self.inner.insert(key.clone(), value);

        // Вытеснение старейших, пока суммарный размер не влезет в лимит.
        while self.bytes.load(Ordering::Relaxed) + size > self.limit {
            let Some(evicted) = order.pop_front() else {
                break;
            };
            // Ключ мог быть вытеснен самим moka (лимит записей) — тогда
            // `remove` вернёт `None` и размер уже вычтен не будет.
            if let Some(old) = self.inner.remove(&evicted) {
                self.bytes.fetch_sub(old.byte_size(), Ordering::Relaxed);
                sizes.remove(&evicted);
            }
        }
        self.bytes.fetch_add(size, Ordering::Relaxed);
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

    /// Каталог кэша.
    pub fn dir(&self) -> &Path {
        &self.dir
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
