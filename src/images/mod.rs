//! Загрузка и декодирование изображений страниц (§8 `AGENTS.md`, этап 5).
//!
//! Пайплайн страницы (§2.3, §8):
//!
//! 1. **URL**: относительный путь из `Gallery.pages[].path` → абсолютный URL
//!    вида `https://i{1-4}.nhentai.net/{path}`; хосты `i1`–`i4` — зеркалы,
//!    при ошибке сети пробуем следующий (порядок детерминирован хешем пути).
//! 2. **Кэш** (§8): память ([`cache::MemoryCache`], moka + лимит байт) →
//!    диск ([`cache::DiskCache`], SHA-256 от URL) → сеть.
//! 3. **Сеть**: `reqwest` без авторизации (CDN отдаёт изображения без ключа,
//!    §2.3); параллельные загрузки ограничиваются семафором (4, §7).
//! 4. **Декодирование**: `image` → RGBA8 → даунскейл до [`ImageLoader::max_width`]
//!    (`fast_image_resize`) → RGBA→BGRA (`swap(0, 2)`, как в GPUI) →
//!    [`gpui::RenderImage`].
//!
//! Блокирующие части (декодирование, диск) выполняются в
//! `background_executor` вызывающей стороной: [`ImageLoader::load`] —
//! `async fn`, его запускают через `cx.background_executor().spawn` (§7).
//!
//! Базовые URL зеркал переопределяются через `NH_RS_IMAGE_HOSTS`
//! (список через запятую) — нужно для тестов и разработки без сети.

pub mod cache;
mod limits;

use std::sync::Arc;

use tokio::sync::Semaphore;

pub use cache::DecodedImage;

use crate::images::cache::{DiskCache, MemoryCache};

/// Максимальная ширина декодированного изображения (px, §8: «даунскейлить
/// больших страниц до размера, разумного для окна»).
const DEFAULT_MAX_WIDTH: u32 = 2048;

/// Число параллельных сетевых загрузок (§7: «ограничивать 4–6»).
const MAX_PARALLEL_DOWNLOADS: usize = 4;

/// Зеркала CDN по умолчанию (§2.3: пул `i1`–`i4`).
const DEFAULT_HOSTS: &str =
    "https://i1.nhentai.net,https://i2.nhentai.net,https://i3.nhentai.net,https://i4.nhentai.net";
const DEFAULT_PREVIEW_HOSTS: &str =
    "https://t1.nhentai.net,https://t2.nhentai.net,https://t3.nhentai.net,https://t4.nhentai.net";

/// Ошибка загрузки или декодирования изображения страницы.
#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    /// Превышен лимит исходных данных или декодирования.
    #[error("image exceeds size limit")]
    TooLarge,
    /// Не удалось прочитать локальную копию.
    #[error("файл оффлайн недоступен")]
    Offline,
    /// Сетевая ошибка (все зеркала попробованы).
    #[error("сеть: {0}")]
    Network(#[source] reqwest::Error),
    /// Активное подключение требует настройки.
    #[error("{0}")]
    Connection(#[from] crate::network::ConnectionError),
    /// Прокси требует действительные учётные данные.
    #[error("proxy authentication required")]
    ProxyAuth,
    /// Сервер вернул статус, не являющийся 2xx.
    #[error("HTTP {0}")]
    Status(u16),
    /// Байты не удалось декодировать как изображение.
    #[error("декодирование: {0}")]
    Decode(#[source] image::ImageError),
    /// Не удалось даунскейлить изображение.
    #[error("даунскейл: {0}")]
    Resize(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// Декодированное изображение не удалось упаковать в `RenderImage`.
    #[error("сборка изображения не удалась")]
    Render,
}

impl ImageError {
    /// Сообщение для пользователя (§8: без технических деталей).
    pub fn user_message_key(&self) -> &'static str {
        match self {
            Self::TooLarge => "Изображение превышает допустимый размер.",
            Self::Offline => "Локальный файл недоступен. Удалите копию и скачайте работу заново.",
            Self::Network(_) => "Не удалось загрузить страницу: проверьте соединение",
            Self::Connection(_) => "Проверьте параметры в разделе «Подключение».",
            Self::ProxyAuth => "Прокси не принял учётные данные.",
            Self::Status(404) => "Страница не найдена на сервере",
            Self::Status(_) => "Сервер отклонил запрос страницы",
            Self::Decode(_) | Self::Resize(_) | Self::Render => {
                "Не удалось обработать изображение страницы"
            }
        }
    }
}

/// Загрузчик изображений страниц: кэш (память + диск) и сеть с ротацией
/// зеркал.
///
/// Дёшев в клонировании через [`ImageLoaderHandle`] (`Arc`); потокобезопасен,
/// используется из фоновых задач ридера.
pub struct ImageLoader {
    network: crate::network::Network,
    hosts: Vec<String>,
    preview_hosts: Vec<String>,
    memory: MemoryCache,
    disk: Option<DiskCache>,
    offline: std::sync::RwLock<std::collections::HashMap<String, std::path::PathBuf>>,
    permits: Arc<Semaphore>,
    max_width: u32,
}

/// Общий доступ к загрузчику (Arc, §7: фоновые задачи).
pub type ImageLoaderHandle = Arc<ImageLoader>;

impl ImageLoader {
    /// Создаёт загрузчик: зеркала из `NH_RS_IMAGE_HOSTS` (или дефолтный пул
    /// `i1`–`i4`), кэш в `ProjectDirs::cache_dir()/images` (если каталоги
    /// доступны), лимит памяти `memory_limit_bytes`.
    pub fn new(memory_limit_bytes: u64, network: crate::network::Network) -> Self {
        let hosts = hosts_from_env();
        // Дисковый кэш: в cache_dir проекта; недоступность каталогов не
        // фатальна — работаем только с кэшем в памяти.
        let disk = crate::settings::Settings::project_dirs()
            .map(|dirs| dirs.cache_dir().join("images"))
            .and_then(|dir| match DiskCache::new(dir) {
                Ok(cache) => Some(cache),
                Err(err) => {
                    tracing::warn!(%err, "дисковый кэш изображений недоступен");
                    None
                }
            });
        let previews = std::env::var("NH_RS_PREVIEW_HOSTS").ok();
        let override_hosts = std::env::var("NH_RS_IMAGE_HOSTS").ok();
        let preview_hosts = parse_hosts(
            previews
                .as_deref()
                .or(override_hosts.as_deref())
                .unwrap_or_default(),
            DEFAULT_PREVIEW_HOSTS,
        );
        let mut loader = Self::build(hosts, memory_limit_bytes, disk, network);
        loader.preview_hosts = preview_hosts;
        loader
    }

    /// Конструктор для тестов и разработки: зеркала, лимит памяти и каталог
    /// дискового кэша задаются явно (`None` — дисковый кэш выключен).
    pub fn for_tests(
        hosts: Vec<String>,
        memory_limit_bytes: u64,
        disk_dir: Option<std::path::PathBuf>,
    ) -> Self {
        let disk = disk_dir.and_then(|dir| match DiskCache::new(dir) {
            Ok(cache) => Some(cache),
            Err(err) => {
                tracing::warn!(%err, "дисковый кэш изображений недоступен");
                None
            }
        });
        let network = crate::network::Network::for_tests(std::time::Duration::from_secs(20));
        Self::build(hosts, memory_limit_bytes, disk, network)
    }

    /// Сборка загрузчика из готовых параметров.
    fn build(
        hosts: Vec<String>,
        memory_limit_bytes: u64,
        disk: Option<DiskCache>,
        network: crate::network::Network,
    ) -> Self {
        Self {
            network,
            preview_hosts: hosts.clone(),
            hosts,
            memory: MemoryCache::new(memory_limit_bytes),
            offline: Default::default(),
            disk,
            permits: Arc::new(Semaphore::new(MAX_PARALLEL_DOWNLOADS)),
            max_width: DEFAULT_MAX_WIDTH,
        }
    }

    pub(crate) fn network(&self) -> &crate::network::Network {
        &self.network
    }

    /// Очищает оба уровня кэша, сохраняя индекс локальных работ.
    pub(crate) fn clear_cache(&self) -> std::io::Result<()> {
        self.memory.clear();
        if let Some(disk) = &self.disk {
            disk.clear()?;
        }
        Ok(())
    }

    /// Лимит кэша в памяти (байты) — для diagnostics/тестов.
    pub fn memory_limit(&self) -> u64 {
        self.memory.limit()
    }

    /// Суммарный размер кэша в памяти (байты).
    pub fn cached_bytes(&self) -> u64 {
        self.memory.cached_bytes()
    }

    /// Абсолютный URL страницы по относительному пути (`path` из
    /// [`PageInfo`](crate::api::models::PageInfo)).
    ///
    /// Порядок зеркал детерминирован хешем пути — одновременные загрузки
    /// разных страниц распределяются по `i1`–`i4` (§2.3).
    pub fn page_url(&self, path: &str) -> String {
        Self::image_url(&self.hosts, path)
    }

    fn image_url(hosts: &[String], path: &str) -> String {
        let path = path.trim_start_matches('/');
        let offset = url_offset(path) % hosts.len();
        let host = &hosts[offset];
        format!("{host}/{path}")
    }

    /// Пути локальных копий задаются только программой, а не ответом API.
    pub(crate) fn index_offline(
        &self,
        index: std::collections::HashMap<String, std::path::PathBuf>,
    ) {
        *self.offline.write().unwrap_or_else(|e| e.into_inner()) = index;
    }

    fn local_bytes(&self, path: &str) -> Result<Option<Vec<u8>>, ImageError> {
        let file = self
            .offline
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(path)
            .cloned();
        file.map(|file| limits::read_file(&file)).transpose()
    }

    /// Берём исходник из существующего кэша или напрямую с CDN, без второй записи в кэш.
    pub(crate) async fn download_original(&self, path: &str) -> Result<Vec<u8>, ImageError> {
        if let Some(bytes) = self.disk.as_ref().and_then(|d| d.get(&self.page_url(path)))
            && image::guess_format(&bytes).is_ok()
        {
            return Ok(bytes);
        }
        let _permit = self.permits.acquire().await.expect("semaphore closed");
        self.fetch(&self.hosts, path).await
    }

    /// Загружает и декодирует страницу по относительному пути.
    ///
    /// Кэш: память → диск → сеть (с ротацией зеркал). Результат кладётся в
    /// оба кэша. Блокирующие части (декодирование, запись на диск) —
    /// вызывающий код запускает [`ImageLoader::load`] в
    /// `background_executor` (§7).
    pub async fn load(&self, path: &str) -> Result<Arc<DecodedImage>, ImageError> {
        self.load_from(&self.hosts, path).await
    }

    /// Загружает обложку или миниатюру с CDN превью через общий кэш.
    pub async fn load_preview(&self, path: &str) -> Result<Arc<DecodedImage>, ImageError> {
        self.load_from(&self.preview_hosts, path).await
    }

    async fn load_from(
        &self,
        hosts: &[String],
        path: &str,
    ) -> Result<Arc<DecodedImage>, ImageError> {
        let url = Self::image_url(hosts, path);

        // 1. Память: декодированное изображение (§8: кэш двухуровневый).
        if let Some(decoded) = self.memory.get(&url) {
            return Ok(decoded);
        }

        if let Some(bytes) = self.local_bytes(path)? {
            let decoded = self.decode(&bytes)?;
            self.memory.insert(url, decoded.clone());
            return Ok(decoded);
        }
        // 2. Диск: исходные байты; декодируем и кладём в память.
        if let Some(bytes) = self.disk.as_ref().and_then(|disk| disk.get(&url)) {
            let decoded = self.decode(&bytes)?;
            self.memory.insert(url.clone(), decoded.clone());
            return Ok(decoded);
        }

        // 3. Сеть: семафор ограничивает параллельные загрузки (§7).
        let _permit = self.permits.acquire().await.expect("semaphore closed");
        let bytes = self.fetch(hosts, path).await?;

        // Диск: Best effort — ошибка записи не ломает загрузку.
        if let Some(disk) = &self.disk
            && let Err(err) = disk.put(&url, &bytes)
        {
            tracing::debug!(%err, "не удалось записать кэш страницы на диск");
        }

        let decoded = self.decode(&bytes)?;
        self.memory.insert(url.clone(), decoded.clone());
        Ok(decoded)
    }

    /// Загружает исходные байты страницы без декодирования (этап 9a: CBZ —
    /// экспорт требует оригинального качества, §9 `AGENTS.md`).
    ///
    /// Кэш: диск → сеть (с ротацией зеркал); результат кладётся на диск
    /// (best effort). Кэш памяти не используется: байты могут не быть
    /// декодируемым изображением (например, GIF-страницы), а ридеру нужны
    /// именно исходные данные. Вызывать в `background_executor` (§7).
    pub async fn load_raw(&self, path: &str) -> Result<Vec<u8>, ImageError> {
        self.load_raw_from(&self.hosts, path).await
    }

    /// Raw cover or thumbnail bytes, reusing the desktop preview cache.
    #[cfg(feature = "local-web")]
    pub(crate) async fn load_raw_preview(&self, path: &str) -> Result<Vec<u8>, ImageError> {
        self.load_raw_from(&self.preview_hosts, path).await
    }

    /// Read a saved thumbnail if the desktop has indexed it for offline reading.
    #[cfg(feature = "local-web")]
    pub(crate) fn preview_from_offline(&self, id: u64, index: usize) -> Option<Vec<u8>> {
        self.local_bytes(&crate::offline::thumb(id, index))
            .ok()
            .flatten()
    }

    async fn load_raw_from(&self, hosts: &[String], path: &str) -> Result<Vec<u8>, ImageError> {
        let url = Self::image_url(hosts, path);

        if let Some(bytes) = self.local_bytes(path)? {
            return Ok(bytes);
        }
        // 1. Диск: исходные байты (§9a: экспорт без перекодировки).
        if let Some(bytes) = self.disk.as_ref().and_then(|disk| disk.get(&url)) {
            return Ok(bytes);
        }

        // 2. Сеть: семафор ограничивает параллельные загрузки (§7).
        let _permit = self.permits.acquire().await.expect("semaphore closed");
        let bytes = self.fetch(hosts, path).await?;

        // Диск: Best effort — ошибка записи не ломает загрузку.
        if let Some(disk) = &self.disk
            && let Err(err) = disk.put(&url, &bytes)
        {
            tracing::debug!(%err, "не удалось записать кэш страницы на диск");
        }

        Ok(bytes)
    }

    /// Загружает страницу в полном доступном разрешении.
    ///
    /// Для предпросмотра в деталях используется тот же дисковый кэш, но
    /// изображение не ограничивается `DEFAULT_MAX_WIDTH`. Результат живёт у
    /// вызывающего экрана и не вытесняет обычные декодированные превью из
    /// общего кэша памяти.
    pub async fn load_full(&self, path: &str) -> Result<Arc<DecodedImage>, ImageError> {
        let bytes = self.load_raw(path).await?;
        self.decode_full(&bytes)
    }

    /// Скачивает байты страницы, пробуя зеркала по кругу (§2.3: fallback).
    ///
    /// Сетевые ошибки и 5xx — пробуем следующее зеркало; 404 и прочие 4xx —
    /// ошибка сразу (зеркала синхронны, повторять бессмысленно).
    async fn fetch(&self, hosts: &[String], path: &str) -> Result<Vec<u8>, ImageError> {
        let http = self.network.images()?;
        let path = path.trim_start_matches('/');
        let offset = url_offset(path) % hosts.len();

        let mut last_network = None;
        for shift in 0..hosts.len() {
            let host = &hosts[(offset + shift) % hosts.len()];
            let url = format!("{host}/{path}");
            match http.get(&url).send().await {
                Ok(response) => {
                    let status = response.status();
                    if status.is_success() {
                        return crate::network::read_body(response, limits::MAX_FILE_BYTES)
                            .await
                            .map_err(|error| match error {
                                crate::network::BodyError::TooLarge => ImageError::TooLarge,
                                crate::network::BodyError::Read(source) => {
                                    ImageError::Network(source)
                                }
                            });
                    }
                    if status == reqwest::StatusCode::PROXY_AUTHENTICATION_REQUIRED {
                        return Err(ImageError::ProxyAuth);
                    }
                    if status.as_u16() >= 500 {
                        // Зеркало деградировало — пробуем следующее.
                        last_network = None;
                        continue;
                    }
                    return Err(ImageError::Status(status.as_u16()));
                }
                Err(err) => {
                    if crate::network::proxy_auth_required(&err) {
                        return Err(ImageError::ProxyAuth);
                    }
                    last_network = Some(err.without_url());
                    continue;
                }
            }
        }

        Err(last_network.map_or(ImageError::Status(502), ImageError::Network))
    }

    /// Декодирует байты в [`DecodedImage`]: RGBA8 → даунскейл → BGRA →
    /// `RenderImage` (§8).
    fn decode(&self, bytes: &[u8]) -> Result<Arc<DecodedImage>, ImageError> {
        self.decode_at_width(bytes, Some(self.max_width))
    }

    fn decode_full(&self, bytes: &[u8]) -> Result<Arc<DecodedImage>, ImageError> {
        self.decode_at_width(bytes, None)
    }

    fn decode_at_width(
        &self,
        bytes: &[u8],
        max_width: Option<u32>,
    ) -> Result<Arc<DecodedImage>, ImageError> {
        let mut rgba = limits::decode_page(bytes)?.into_rgba8();

        // Даунскейл больших страниц (§8): сохраняем пропорции.
        if let Some(max_width) = max_width.filter(|width| rgba.width() > *width) {
            rgba = resize_to_width(&rgba, max_width)?;
        }

        // RGBA → BGRA: тот же обмен байт, что и в GPUI (§8). Буфер RGBA
        // кратен 4 байт по построению, остаток `as_chunks_mut` пуст.
        let (chunks, _) = rgba.as_chunks_mut::<4>();
        for pixel in chunks {
            pixel.swap(0, 2);
        }

        let width = rgba.width();
        let height = rgba.height();
        let buffer = image::ImageBuffer::into_raw(rgba);
        let rgba_image =
            image::ImageBuffer::from_raw(width, height, buffer).ok_or(ImageError::Render)?;
        let frame = image::Frame::new(rgba_image);
        let render_image = gpui::RenderImage::new(vec![frame]);

        Ok(Arc::new(DecodedImage {
            image: Arc::new(render_image),
            width,
            height,
        }))
    }
}

impl Default for ImageLoader {
    fn default() -> Self {
        Self::new(
            DEFAULT_MEMORY_LIMIT_BYTES,
            crate::network::Network::new(Default::default()),
        )
    }
}

pub(crate) use limits::decode_page;

#[cfg(test)]
impl ImageLoader {
    /// Предзаполняет дисковый кэш для пути страницы — для тестов других
    /// модулей (поле `disk` приватно). Ошибка, если дисковый кэш выключен.
    pub fn seed_disk_cache_for_tests(&self, path: &str, bytes: &[u8]) -> std::io::Result<()> {
        let url = self.page_url(path);
        self.disk
            .as_ref()
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "дисковый кэш выключен")
            })?
            .put(&url, bytes)
    }
}

/// Лимит кэша в памяти по умолчанию: 256 МБ (§8).
pub const DEFAULT_MEMORY_LIMIT_BYTES: u64 = 256 * 1024 * 1024;

/// Зеркала из `NH_RS_IMAGE_HOSTS` (список через запятую) или дефолтный пул
/// `i1`–`i4`. Пустые элементы отбрасываются; если список получился пустым —
/// дефолтный пул.
fn hosts_from_env() -> Vec<String> {
    let configured = std::env::var("NH_RS_IMAGE_HOSTS").unwrap_or_default();
    parse_hosts(&configured, DEFAULT_HOSTS)
}

fn parse_hosts(configured: &str, defaults: &str) -> Vec<String> {
    let hosts = configured
        .split(',')
        .map(|host| host.trim().trim_end_matches('/').to_string())
        .filter(|host| !host.is_empty())
        .collect::<Vec<_>>();
    if hosts.is_empty() {
        defaults.split(',').map(str::to_string).collect()
    } else {
        hosts
    }
}

/// Даунскейл RGBA-изображения до ширины `max_width` с сохранением пропорций.
fn resize_to_width(
    src: &image::ImageBuffer<image::Rgba<u8>, Vec<u8>>,
    max_width: u32,
) -> Result<image::ImageBuffer<image::Rgba<u8>, Vec<u8>>, ImageError> {
    use fast_image_resize::{
        ResizeOptions, Resizer,
        images::{Image, ImageRef},
        pixels::PixelType,
    };

    let (width, height) = (src.width(), src.height());
    let new_height = ((height as f32) * (max_width as f32) / (width as f32))
        .round()
        .max(1.) as u32;

    let source = ImageRef::new(width, height, src.as_raw(), PixelType::U8x4)
        .map_err(|err| ImageError::Resize(Box::new(err)))?;
    let mut destination = Image::new(max_width, new_height, PixelType::U8x4);
    Resizer::new()
        .resize(&source, &mut destination, Some(&ResizeOptions::new()))
        .map_err(|err| ImageError::Resize(Box::new(err)))?;

    let buffer = destination.into_vec();
    image::ImageBuffer::from_raw(max_width, new_height, buffer).ok_or(ImageError::Render)
}

/// Детерминированное смещение по зеркалам: хеш пути (FNV-1a, без зависимостей).
fn url_offset(path: &str) -> usize {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in path.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat};
    use wiremock::matchers;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Тестовый загрузчик с одним зеркалом (mock-сервер wiremock), без
    /// дискового кэша: герметично, не зависит от окружения.
    fn loader_at(uri: &str) -> ImageLoader {
        ImageLoader::for_tests(vec![uri.to_string()], 16 * 1024 * 1024, None)
    }

    /// Тестовое изображение: `width×height`, возвращает PNG-байты.
    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let image = DynamicImage::new_rgb8(width, height);
        let mut buffer = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut buffer), ImageFormat::Png)
            .expect("encode png");
        buffer
    }

    /// Загрузка: 200 → декодированное изображение с размерами исходника.
    #[tokio::test]
    async fn load_decodes_image() {
        let server = MockServer::start().await;
        let bytes = png_bytes(64, 32);
        Mock::given(matchers::method("GET"))
            .and(matchers::path("/galleries/000001/decode.png"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.clone()))
            .expect(1)
            .mount(&server)
            .await;

        let loader = loader_at(&server.uri());
        let decoded = loader
            .load("galleries/000001/decode.png")
            .await
            .expect("load");
        assert_eq!(decoded.width, 64);
        assert_eq!(decoded.height, 32);
        assert!(!decoded.image.as_bytes(0).unwrap().is_empty());
    }

    /// Повторная загрузка берётся из кэша памяти — сети нет (expect(1)).
    #[tokio::test]
    async fn second_load_hits_cache() {
        let server = MockServer::start().await;
        let bytes = png_bytes(16, 16);
        Mock::given(matchers::method("GET"))
            .and(matchers::path("/galleries/000001/cached.png"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
            .expect(1)
            .mount(&server)
            .await;

        let loader = loader_at(&server.uri());
        let path = "galleries/000001/cached.png";
        let first = loader.load(path).await.expect("first load");
        let second = loader.load(path).await.expect("second load");
        assert_eq!(first.width, second.width);
        // Память наполнена.
        assert!(loader.cached_bytes() > 0);
    }

    /// Загрузка с диска: запись есть, сети нет; данные декодируются.
    #[tokio::test]
    async fn load_from_disk_cache_without_network() {
        let dir = std::env::temp_dir().join(format!("nh-rs-imgdisk-{}", std::process::id()));
        let loader = ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            16 * 1024 * 1024,
            Some(dir.clone()),
        );

        // Предзаполняем дисковый кэш тем же URL, который построит loader.
        let path = "galleries/000001/fromdisk.png";
        let url = loader.page_url(path);
        loader
            .disk
            .as_ref()
            .expect("disk cache")
            .put(&url, &png_bytes(24, 12))
            .expect("put");

        let decoded = loader.load(path).await.expect("load from disk");
        assert_eq!(decoded.width, 24);
        assert_eq!(decoded.height, 12);
        // Декодированное изображение попало в кэш памяти.
        assert!(loader.cached_bytes() > 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Зеркала: первое отдаёт 500 — loader пробует следующее и успешен.
    #[tokio::test]
    async fn load_rotates_hosts_on_server_error() {
        let bad = MockServer::start().await;
        let good = MockServer::start().await;
        let bytes = png_bytes(8, 8);

        // «Плохое» зеркало: все пути — 500.
        Mock::given(matchers::method("GET"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&bad)
            .await;
        // «Хорошее» зеркало: любой путь — изображение. (Путь кандидата
        // подобран ниже, но матчить его точечно не нужно: ротация должна
        // прийти именно сюда.)
        Mock::given(matchers::method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
            .expect(1)
            .mount(&good)
            .await;

        // Подбираем путь, при котором смещение — зеркало с индексом 0
        // («плохое»): ротация гарантированно срабатывает. Смещение в `fetch`
        // считается по полному пути — берём тот же путь целиком.
        let mut path = String::new();
        for index in 0..64 {
            let candidate = format!("galleries/000001/rotate{index}.png");
            if url_offset(&candidate).is_multiple_of(2) {
                path = candidate;
                break;
            }
        }
        assert!(!path.is_empty(), "найден путь с первым зеркалом");

        let loader = ImageLoader::for_tests(vec![bad.uri(), good.uri()], 16 * 1024 * 1024, None);
        let decoded = loader.load(&path).await.expect("load after rotation");
        assert_eq!(decoded.width, 8);
    }

    /// 404 на всех зеркалах — ошибка [`ImageError::Status`], без декодирования.
    #[tokio::test]
    async fn load_not_found() {
        let server = MockServer::start().await;
        Mock::given(matchers::method("GET"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let loader = loader_at(&server.uri());
        let err = loader
            .load("galleries/000001/missing.png")
            .await
            .expect_err("404");
        assert!(matches!(err, ImageError::Status(404)));
        assert_eq!(err.user_message_key(), "Страница не найдена на сервере");
    }

    /// Битые байты — ошибка декодирования (без паники).
    #[tokio::test]
    async fn load_garbage_decode_error() {
        let server = MockServer::start().await;
        Mock::given(matchers::method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"not-an-image".to_vec()))
            .mount(&server)
            .await;

        let loader = loader_at(&server.uri());
        let err = loader
            .load("galleries/000001/garbage.png")
            .await
            .expect_err("decode error");
        assert!(matches!(err, ImageError::Decode(_)));
    }

    /// `load_raw`: байты возвращаются как есть, без декодирования (этап 9a:
    /// CBZ-экспорт — оригинальное качество; «мусор» не является изображением,
    /// но `load_raw` его примет, в отличие от `load`).
    #[tokio::test]
    async fn load_raw_returns_bytes_without_decoding() {
        let server = MockServer::start().await;
        let bytes = b"raw-bytes-not-an-image".to_vec();
        Mock::given(matchers::method("GET"))
            .and(matchers::path("/galleries/000001/raw.bin"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.clone()))
            .expect(1)
            .mount(&server)
            .await;

        let loader = loader_at(&server.uri());
        let result = loader
            .load_raw("galleries/000001/raw.bin")
            .await
            .expect("load_raw");
        assert_eq!(result, bytes);
    }

    /// `load_raw` берёт байты из дискового кэша — сети нет (этап 9a).
    #[tokio::test]
    async fn load_raw_uses_disk_cache() {
        let dir = std::env::temp_dir().join(format!("nh-rs-imgraw-{}", std::process::id()));
        // Зеркало заведомо недоступно: успех возможен только с диска.
        let loader = ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            16 * 1024 * 1024,
            Some(dir.clone()),
        );
        let path = "galleries/000001/fromdisk.bin";
        let bytes = b"cached raw bytes".to_vec();
        loader
            .seed_disk_cache_for_tests(path, &bytes)
            .expect("seed");

        let result = loader.load_raw(path).await.expect("load_raw from disk");
        assert_eq!(result, bytes);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `load_raw`: 404 — ошибка [`ImageError::Status`] (без декодирования).
    #[tokio::test]
    async fn load_raw_not_found() {
        let server = MockServer::start().await;
        Mock::given(matchers::method("GET"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let loader = loader_at(&server.uri());
        let err = loader
            .load_raw("galleries/000001/missing.bin")
            .await
            .expect_err("404");
        assert!(matches!(err, ImageError::Status(404)));
    }

    /// Даунскейл: изображение шире `max_width` уменьшается с сохранением
    /// пропорций (§8).
    #[tokio::test]
    async fn load_downscales_wide_images() {
        let server = MockServer::start().await;
        // 3000×1000 — шире дефолтного лимита 2048.
        let bytes = png_bytes(3000, 1000);
        Mock::given(matchers::method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
            .mount(&server)
            .await;

        let loader = loader_at(&server.uri());
        let decoded = loader
            .load("galleries/000001/wide.png")
            .await
            .expect("load");
        assert_eq!(decoded.width, 2048);
        // Пропорции сохранены: 1000 * 2048 / 3000 ≈ 683.
        assert!(
            (680..=686).contains(&decoded.height),
            "height={}",
            decoded.height
        );
    }

    /// `page_url`: детерминирован, путь нормализуется (ведущий слэш убирается).
    #[test]
    fn page_url_is_deterministic() {
        let loader = ImageLoader::for_tests(vec!["https://i1.nhentai.net".into()], 1024, None);
        let url = loader.page_url("galleries/000001/1.jpg");
        assert_eq!(url, "https://i1.nhentai.net/galleries/000001/1.jpg");
        assert_eq!(url, loader.page_url("/galleries/000001/1.jpg"));
    }

    /// Ротация зеркал распределяет пути по всем хостам (FNV-хеш).
    #[test]
    fn page_url_spreads_over_hosts() {
        let loader = ImageLoader::for_tests(
            vec![
                "https://h1.invalid".into(),
                "https://h2.invalid".into(),
                "https://h3.invalid".into(),
                "https://h4.invalid".into(),
            ],
            1024,
            None,
        );
        let mut hosts = std::collections::HashSet::new();
        for index in 0..64 {
            let url = loader.page_url(&format!("galleries/000001/{index}.jpg"));
            // Хост — третья компонент URL (`https://host/path`).
            let host = url.split('/').nth(2).unwrap_or_default();
            hosts.insert(host.to_string());
        }
        assert_eq!(hosts.len(), 4, "пути распределились по всем зеркалам");
    }
}
