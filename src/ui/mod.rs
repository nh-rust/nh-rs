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
