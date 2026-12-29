//! Модуль UI: экраны Onboarding, выбора хранилища, ключа (§6, §6.2 `AGENTS.md`),
//! каталога (Library, этап 3), страницы тайтла (Details, этап 3), ридера
//! (Reader, этап 5), настроек (Settings, этап 6), тегов (Tags, этап 7a),
//! закладок/истории (Saved, этап 8a) и подписок (Followed, этап 9b);
//! палитра тем (§9).

mod artists;
mod catalog_tags;
pub(crate) mod components;
pub(crate) mod confirm;
pub(crate) mod connection;
pub mod details;
pub mod followed;
pub(crate) mod i18n;
pub(crate) mod input;
pub mod library;
pub mod onboarding;
mod previews;
pub(crate) mod profile;
pub mod reader;
pub mod saved;
pub(crate) mod scale;
pub mod settings;
pub mod shelf;
pub mod tags;
pub mod theme;

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

gpui_kit_assets::icon_assets!(
    GalleryIcons,
    [
        BookOpenCheck,
        Bookmark,
        BookmarkCheck,
        Download,
        FileArchive,
        MessageSquare,
        Save,
        SquarePen,
        Trash,
        X,
        ZoomIn,
        ZoomOut,
    ]
);

/// GPUI component assets plus the additional gallery action icons.
pub(crate) struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        match GalleryIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit_assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut paths = gpui_kit_assets::Assets.list(path)?;
        paths.extend(GalleryIcons.list(path)?);
        Ok(paths)
    }
}
