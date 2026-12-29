//! Постоянные оффлайн-копии. Каждая работа публикуется целиком переименованием
//! каталога. Пути на диске строятся из числовых ID и индексов страниц.
use crate::api::Gallery;
use crate::images::ImageLoaderHandle;
use crate::settings::{Settings, atomic_write};
use crate::ui::confirm::confirm_storage;
use crate::ui::i18n::{tr, tr_format};
use gpui::{App, Context, Entity, Window};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Serialize, Deserialize)]
pub(crate) struct CopyInfo {
    pub gallery: Gallery,
    pub saved_at: u64,
    #[serde(skip)]
    pub bytes: Option<u64>,
}
impl CopyInfo {
    pub fn thumbnail(&self) -> String {
        thumb(self.gallery.id, 0)
    }
}

/// Отдельные ключи превью не вытесняют обычные обложки сервиса.
pub(crate) fn thumb(id: u64, index: usize) -> String {
    format!("offline:{id}:{index}")
}

fn read_library(root: &Path) -> Vec<CopyInfo> {
    let mut copies = Vec::new();
    let Ok(dir) = fs::read_dir(root) else {
        return copies;
    };
    for item in dir.flatten() {
        let Some(id) = item
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u64>().ok())
        else {
            continue;
        };
        let path = root.join(id.to_string());
        let Some(mut info) = read_copy(&path, id) else {
            continue;
        };
        info.bytes = copy_bytes(&path, info.gallery.pages.len()).ok();
        copies.push(info);
    }
    copies.sort_by_key(|e| std::cmp::Reverse(e.saved_at));
    copies
}

fn read_copy(path: &Path, id: u64) -> Option<CopyInfo> {
    let bytes = fs::read(path.join("gallery.json")).ok()?;
    let info: CopyInfo = serde_json::from_slice(&bytes).ok()?;
    (info.gallery.id == id && !info.gallery.pages.is_empty()).then_some(info)
}

/// Common location for downloaded galleries in the desktop and web readers.
pub(crate) fn library_root() -> Option<PathBuf> {
    Settings::project_dirs().map(|dirs| dirs.data_dir().join("offline"))
}

/// Find saved metadata by numeric ID without relying on a UI entity.
#[cfg(feature = "local-web")]
pub(crate) fn local_gallery(id: u64) -> Option<Gallery> {
    let dir = library_root()?.join(id.to_string());
    read_copy(&dir, id).map(|info| info.gallery)
}

fn copy_bytes(dir: &Path, pages: usize) -> io::Result<u64> {
    let mut bytes = fs::metadata(dir.join("gallery.json"))?.len();
    for page in 0..pages {
        for suffix in ["page", "jpg"] {
            let meta = fs::symlink_metadata(dir.join(format!("{page}.{suffix}")))?;
            if !meta.is_file() {
                return Err(io::Error::other("ожидался файл страницы"));
            }
            bytes += meta.len();
        }
    }
    Ok(bytes)
}

fn rebuild_index(root: &Path, entries: &[CopyInfo], loader: &ImageLoaderHandle) {
    let mut index = HashMap::new();
    for entry in entries {
        let dir = root.join(entry.gallery.id.to_string());
        for (i, page) in entry.gallery.pages.iter().enumerate() {
            index.insert(page.path.clone(), dir.join(format!("{i}.page")));
            index.insert(thumb(entry.gallery.id, i), dir.join(format!("{i}.jpg")));
        }
    }
    loader.index_offline(index);
}

/// Удаляем только каталоги работ, вошедших в подтверждённый список.
/// Чужие файлы (например, CBZ в той же папке) и незавершённые загрузки остаются.
fn remove_copies(root: &Path, ids: &[u64]) -> Vec<u64> {
    ids.iter()
        .copied()
        .filter(|id| match remove_copy(&root.join(id.to_string())) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!(%e,"не удалось удалить локальную копию");
                false
            }
        })
        .collect()
}

fn remove_copy(dir: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    if !meta.is_dir() {
        return Err(io::Error::other("ожидался каталог работы"));
    }
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        if matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("page" | "jpg")
        ) && path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|name| name.parse::<usize>().is_ok())
            && item.file_type()?.is_file()
        {
            fs::remove_file(path)?;
        }
    }
    if let Err(err) = fs::remove_file(dir.join("gallery.json"))
        && err.kind() != io::ErrorKind::NotFound
    {
        return Err(err);
    }
    if let Err(err) = fs::remove_dir(dir)
        && err.kind() != io::ErrorKind::DirectoryNotEmpty
    {
        return Err(err);
    }
    Ok(())
}

struct Pending(PathBuf);
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn save_copy(
    root: &Path,
    loader: &ImageLoaderHandle,
    gallery: Gallery,
    mut progress: impl FnMut(usize),
) -> io::Result<CopyInfo> {
    if gallery.pages.is_empty() || gallery.num_pages as usize > gallery.pages.len() {
        return Err(io::Error::other("список страниц неполный"));
    }
    let target = root.join(gallery.id.to_string());
    if target.join("gallery.json").exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "работа уже скачана",
        ));
    }
    fs::create_dir_all(root)?;
    let staging = root.join(format!(
        ".{}-{}-{}",
        gallery.id,
        std::process::id(),
        crate::store::now_secs()
    ));
    fs::create_dir(&staging)?;
    let pending = Pending(staging);
    for (i, page) in gallery.pages.iter().enumerate() {
        let bytes = loader
            .download_original(&page.path)
            .await
            .map_err(io::Error::other)?;
        let image = crate::images::decode_page(&bytes).map_err(io::Error::other)?;
        atomic_write(&pending.0.join(format!("{i}.page")), &bytes)?;
        let preview = image.thumbnail(240, 360).to_rgb8();
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpg)
            .encode_image(&preview)
            .map_err(io::Error::other)?;
        atomic_write(&pending.0.join(format!("{i}.jpg")), &jpg)?;
        progress(i + 1);
    }
    let mut info = CopyInfo {
        gallery,
        saved_at: crate::store::now_secs(),
        bytes: None,
    };
    atomic_write(&pending.0.join("gallery.json"), &serde_json::to_vec(&info)?)?;
    info.bytes = copy_bytes(&pending.0, info.gallery.pages.len()).ok();
    if target.exists() {
        if !target.symlink_metadata()?.is_dir() {
            return Err(io::Error::other("ожидался каталог работы"));
        }
        // После очистки рядом могут остаться экспортированные архивы. Метаданные публикуем последними.
        for i in 0..info.gallery.pages.len() {
            for suffix in ["page", "jpg"] {
                let name = format!("{i}.{suffix}");
                fs::rename(pending.0.join(&name), target.join(&name))?;
            }
        }
        fs::rename(pending.0.join("gallery.json"), target.join("gallery.json"))?;
    } else {
        fs::rename(&pending.0, target)?;
    }
    Ok(info)
}

/// Общее состояние для карточек и деталей, в том числе при смене экрана.
pub(crate) struct Downloads {
    pub clearing: bool,
    pub cleanup_notice: Option<Result<&'static str, &'static str>>,
    root: Option<PathBuf>,
    loader: ImageLoaderHandle,
    pub entries: Vec<CopyInfo>,
    pub running: HashMap<u64, usize>,
    running_total: HashMap<u64, usize>,
    pub failed: HashSet<u64>,
    pub deleting: HashSet<u64>,
    pub delete_error: Option<u64>,
    pub loading: bool,
}
impl Downloads {
    pub fn new(loader: ImageLoaderHandle, root: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let path = root.clone();
        let images = loader.clone();
        let task = cx.background_executor().spawn(async move {
            let Some(path) = path else { return vec![] };
            let entries = read_library(&path);
            rebuild_index(&path, &entries, &images);
            entries
        });
        cx.spawn(async move |this, cx| {
            let entries = task.await;
            let _ = this.update(cx, |d, cx| {
                d.entries = entries;
                d.loading = false;
                cx.notify();
            });
        })
        .detach();
        Self {
            root,
            loader,
            entries: Vec::new(),
            running: HashMap::new(),
            running_total: HashMap::new(),
            failed: HashSet::new(),
            deleting: HashSet::new(),
            delete_error: None,
            loading: true,
            clearing: false,
            cleanup_notice: None,
        }
    }
    pub fn gallery(&self, id: u64) -> Option<&Gallery> {
        self.entries
            .iter()
            .find(|e| e.gallery.id == id)
            .map(|e| &e.gallery)
    }
    pub fn start(&mut self, gallery: &Gallery, cx: &mut Context<Self>) {
        let id = gallery.id;
        if self.clearing
            || self.loading
            || self.gallery(id).is_some()
            || self.running.contains_key(&id)
        {
            return;
        }
        let Some(root) = self.root.clone() else {
            self.failed.insert(id);
            cx.notify();
            return;
        };
        self.running.insert(id, 0);
        self.running_total.insert(id, gallery.pages.len());
        self.failed.remove(&id);
        cx.notify();
        let loader = self.loader.clone();
        let gallery = gallery.clone();
        cx.spawn(async move |this, cx| {
            let total = gallery.pages.len();
            let worker = cx.background_executor().clone();
            let counter = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let sent = counter.clone();
            let task = worker.spawn(async_compat::Compat::new(async move {
                save_copy(&root, &loader, gallery, |n| {
                    sent.store(n, std::sync::atomic::Ordering::Relaxed)
                })
                .await
            }));
            let progress = this.clone();
            let ticker = cx.spawn(async move |cx| {
                let mut last = 0;
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(200))
                        .await;
                    let n = counter.load(std::sync::atomic::Ordering::Relaxed);
                    if n != last {
                        last = n;
                        let _ = progress.update(cx, |d, cx| {
                            d.running.insert(id, n);
                            cx.notify();
                        });
                    }
                    if n >= total {
                        break;
                    }
                }
            });
            let result = task.await;
            drop(ticker);
            let _ = this.update(cx, |d, cx| {
                d.running.remove(&id);
                d.running_total.remove(&id);
                match result {
                    Ok(info) => {
                        d.entries.insert(0, info);
                        d.reindex();
                    }
                    Err(err) => {
                        tracing::warn!(%err,"не удалось сохранить оффлайн-копию");
                        d.failed.insert(id);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn reindex(&self) {
        if let Some(root) = &self.root {
            rebuild_index(root, &self.entries, &self.loader);
        }
    }
    pub fn confirm_remove(entity: &Entity<Self>, id: u64, window: &mut Window, cx: &mut App) {
        let Some(gallery) = entity.read(cx).gallery(id) else {
            return;
        };
        let detail = tr_format!(
            "«{}»\nСкачанные страницы и превью будут удалены. История, избранное и архивы CBZ сохранятся.",
            "“{}”\nDownloaded pages and previews will be deleted. History, favorites, and CBZ archives will be kept.",
            gallery.display_title()
        );
        let entity = entity.clone();
        confirm_storage(
            window,
            cx,
            "Удалить оффлайн-копию?",
            detail,
            "Удалить",
            move |cx| {
                entity.update(cx, |d, cx| d.remove(id, cx));
            },
        );
    }

    /// Блокировка очистки до завершения загрузок и других операций с файлами.
    pub(crate) fn storage_busy(&self) -> bool {
        self.loading || self.clearing || !self.running.is_empty() || !self.deleting.is_empty()
    }

    /// Общий прогресс фоновых загрузок для верхней панели приложения.
    pub(crate) fn progress(&self) -> Option<(usize, usize)> {
        if self.running.is_empty() {
            return None;
        }
        let done = self.running.values().sum();
        let total = self.running_total.values().sum::<usize>().max(1);
        Some((done, total))
    }

    /// Подтверждение и результат принадлежат общей библиотеке: переход между
    /// разделами не отменяет начатое удаление и не запускает его повторно.
    pub(crate) fn confirm_clear(
        entity: &Entity<Self>,
        offline: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let d = entity.read(cx);
        if d.storage_busy() || (offline && d.entries.is_empty()) {
            return;
        }
        let (question, detail) = if offline {
            (
                "Удалить все оффлайн-копии?",
                tr_format!(
                    "Количество работ: {}. Скачанные страницы и превью будут удалены. История, избранное и архивы CBZ сохранятся.",
                    "Galleries: {}. Downloaded pages and previews will be deleted. History, favorites, and CBZ archives will be kept.",
                    d.entries.len()
                ),
            )
        } else {
            (
                "Очистить кэш приложения?",
                tr(
                    "Временные изображения будут удалены из памяти и с диска. Скачанные работы останутся доступны.",
                ),
            )
        };
        let entity = entity.clone();
        confirm_storage(window, cx, question, detail, "Очистить", move |cx| {
            entity.update(cx, |d, cx| d.clear_storage(offline, cx));
        });
    }

    fn clear_storage(&mut self, offline: bool, cx: &mut Context<Self>) {
        if self.storage_busy() {
            return;
        }
        self.clearing = true;
        self.cleanup_notice = None;
        cx.notify();
        let loader = self.loader.clone();
        let root = self.root.clone();
        let ids: Vec<_> = self.entries.iter().map(|e| e.gallery.id).collect();
        let task = cx.background_executor().spawn(async move {
            if offline {
                let Some(dir) = root else {
                    return (false, Vec::new());
                };
                let removed = remove_copies(&dir, &ids);
                (removed.len() == ids.len(), removed)
            } else {
                (loader.clear_cache().is_ok(), Vec::new())
            }
        });
        cx.spawn(async move |this, cx| {
            let (success, removed) = task.await;
            let _ = this.update(cx, |d, cx| {
                d.clearing = false;
                if offline {
                    let removed: HashSet<_> = removed.into_iter().collect();
                    d.entries
                        .retain(|entry| !removed.contains(&entry.gallery.id));
                    d.delete_error = None;
                    d.reindex();
                }
                d.cleanup_notice = Some(match (offline, success) {
                    (true, true) => Ok("Оффлайн-копии удалены"),
                    (true, false) => {
                        Err("Не удалось удалить все оффлайн-копии. Повторите очистку.")
                    }
                    (false, true) => Ok("Кэш очищен"),
                    (false, false) => Err("Не удалось полностью очистить кэш."),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn remove(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.clearing {
            return;
        }
        let Some(root) = &self.root else {
            return;
        };
        if self.gallery(id).is_none() || !self.deleting.insert(id) {
            return;
        }
        let path = root.join(id.to_string());
        self.delete_error = None;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { remove_copy(&path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |d, cx| {
                d.deleting.remove(&id);
                match result {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => d.delete_error = Some(id),
                    _ => {
                        d.entries.retain(|entry| entry.gallery.id != id);
                        d.reindex();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::mock::mock_gallery;
    use crate::images::ImageLoader;
    use std::sync::Arc;

    #[tokio::test]
    async fn restart_without_cache_reads_pages_and_thumbnails_and_rejects_duplicate() {
        let root = std::env::temp_dir().join(format!("nh-offline-test-{}", std::process::id()));
        let cache = root.join("cache");
        let data = root.join("offline");
        let gallery = mock_gallery(42);
        let server = wiremock::MockServer::start().await;
        let loader = Arc::new(ImageLoader::for_tests(
            vec![server.uri()],
            1024,
            Some(cache.clone()),
        ));
        let mut png = io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(6, 8)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        for page in &gallery.pages {
            loader
                .seed_disk_cache_for_tests(&page.path, png.get_ref())
                .unwrap();
        }
        let mut incomplete = gallery.clone();
        incomplete.pages.pop();
        assert!(save_copy(&data, &loader, incomplete, |_| {}).await.is_err());
        assert!(read_library(&data).is_empty());
        save_copy(&data, &loader, gallery.clone(), |_| {})
            .await
            .unwrap();
        let keep = cache.join("other.cbz");
        fs::write(&keep, b"keep").unwrap();
        let first = &gallery.pages[0].path;
        loader.load(first).await.unwrap();
        assert!(loader.cached_bytes() > 0);
        loader.clear_cache().unwrap();
        assert_eq!(loader.cached_bytes(), 0);
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
        assert_eq!(fs::read(&keep).unwrap(), b"keep");
        let fresh = Arc::new(ImageLoader::for_tests(vec![server.uri()], 1024, None));
        let entries = read_library(&data);
        assert_eq!(entries.len(), 1);
        rebuild_index(&data, &entries, &fresh);
        assert!(
            save_copy(&data, &fresh, gallery.clone(), |_| panic!())
                .await
                .is_err()
        );
        for (index, page) in gallery.pages.iter().enumerate() {
            assert_eq!(fresh.load(&page.path).await.unwrap().width, 6);
            assert_eq!(fresh.load_raw(&page.path).await.unwrap(), *png.get_ref());
            fresh.load_preview(&thumb(42, index)).await.unwrap();
        }
        assert!(server.received_requests().await.unwrap().is_empty());
        let archive = data.join("42/export.cbz");
        fs::write(&archive, b"archive").unwrap();
        let other = data.join(".partial");
        fs::create_dir(&other).unwrap();
        assert_eq!(remove_copies(&data, &[42]), vec![42]);
        assert!(read_library(&data).is_empty());
        assert!(!data.join("42/0.page").exists());
        assert!(!data.join("42/0.jpg").exists());
        assert!(other.is_dir());
        assert_eq!(fs::read(archive).unwrap(), b"archive");
        fs::remove_dir_all(root).unwrap();
    }
}
