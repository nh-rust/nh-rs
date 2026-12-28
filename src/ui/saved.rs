//! Экран «Избранное / История» (§3 `AGENTS.md`, этап 8a).
//!
//! Данные — локальное хранилище ([`crate::store`]): закладки и история
//! чтения читаются из `data_dir` при создании экрана. Клик по карточке
//! фиксирует [`open`](SavedView::take_open) — AppView открывает галерею
//! (экран Details); у закладок есть «Удалить». Вкладки режимов —
//! [`SavedMode`]: «Избранное» и «История».
//!
//! Флаги `open`/`back` забирает AppView (паттерн §6.2: notify → take).

use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use crate::ui::scale::scaled_px;

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::{Disableable as _, h_flex, v_flex};
use secrecy::SecretString;

use crate::api::{ApiError, ApiHandle, GalleryListItem, Pagination, Tag};
use crate::images::ImageLoaderHandle;
use crate::offline::Downloads;
use crate::store::{self, BookmarkEntry, HistoryEntry};
use crate::ui::previews::Previews;
use crate::ui::theme::{Palette, current_palette};

use super::artists::ArtistLookup;
use super::card_tags::{self, TagCache};

const GRID_COLUMNS: usize = 10;

/// Режим экрана: список закладок или история чтения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMode {
    /// Локальные закладки.
    Bookmarks,
    /// Избранное аккаунта nhentai.
    Favorites,
    /// История чтения.
    History,
    /// Полные локальные копии.
    Offline,
}

impl SavedMode {
    /// Заголовок экрана.
    pub fn title(self) -> &'static str {
        tr_static(match self {
            Self::Bookmarks => "Закладки",
            Self::Favorites => "Избранное nhentai",
            Self::History => "История",
            Self::Offline => "Оффлайн",
        })
    }
}

/// Экран «Избранное / История».
pub struct SavedView {
    mode: SavedMode,
    bookmarks: Vec<BookmarkEntry>,
    history: Vec<HistoryEntry>,
    previews: Previews,
    downloads: Entity<Downloads>,
    api: ApiHandle,
    artist_lookup: ArtistLookup,
    tag_cache: TagCache,
    expanded_tags: std::collections::HashSet<u64>,
    artist_task: Task<()>,
    favorites: Option<AccountFavorites>,
    /// Выбрана галерея (AppView забирает через `take_open`).
    open: Option<u64>,
    tag_clicked: Option<crate::api::Tag>,
    /// Запрошен возврат (AppView забирает через `take_back`).
    back: bool,
}

struct AccountFavorites {
    key: SecretString,
    page: u32,
    requested: u32,
    result: Option<Pagination<GalleryListItem>>,
    error: Option<ApiError>,
    task: Option<Task<()>>,
}

impl SavedView {
    /// Создаёт экран и читает данные хранилища (локальные файлы — быстро,
    /// синхронно; битый файл уже обработан [`crate::store`]).
    pub fn new(
        mode: SavedMode,
        api: ApiHandle,
        loader: ImageLoaderHandle,
        downloads: Entity<Downloads>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&downloads, |_, _, cx| cx.notify()).detach();
        let mut view = Self {
            downloads,
            mode,
            bookmarks: store::load_bookmarks(),
            history: store::load_history(),
            previews: Previews::new(loader, cx).with_history_lookup(api.clone()),
            api,
            artist_lookup: ArtistLookup::default(),
            tag_cache: TagCache::default(),
            expanded_tags: Default::default(),
            artist_task: Task::ready(()),
            favorites: None,
            open: None,
            tag_clicked: None,
            back: false,
        };
        view.fetch_missing_artists(cx);
        view
    }

    /// Загружает список галерей текущего аккаунта.
    pub(crate) fn connect_account(&mut self, key: SecretString, cx: &mut Context<Self>) {
        self.favorites = Some(AccountFavorites {
            key,
            page: 1,
            requested: 1,
            result: None,
            error: None,
            task: None,
        });
        self.load_favorites(1, cx);
    }

    fn load_favorites(&mut self, page: u32, cx: &mut Context<Self>) {
        let Some(state) = &mut self.favorites else {
            return;
        };
        state.requested = page;
        state.error = None;
        let request = self.api.favorites(&state.key, page);
        state.task = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |view, cx| {
                let Some(state) = &mut view.favorites else {
                    return;
                };
                state.task = None;
                match result {
                    Ok(result) => {
                        let last = result.num_pages.unwrap_or(page).max(1);
                        if page > last {
                            view.load_favorites(last, cx);
                            return;
                        }
                        state.page = page;
                        state.result = Some(result);
                        view.fetch_favorite_tags(cx);
                    }
                    Err(error) => state.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Забирает выбранную галерею (AppView: открыть Details).
    pub fn take_open(&mut self) -> Option<u64> {
        std::mem::take(&mut self.open)
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    /// Раздел для подсветки в панели.
    /// Забирает выбранного автора для перехода в каталог.
    pub(crate) fn take_tag_clicked(&mut self) -> Option<crate::api::Tag> {
        self.tag_clicked.take()
    }

    pub(crate) fn mode(&self) -> SavedMode {
        self.mode
    }

    pub(crate) fn remember_details_tags(
        &mut self,
        id: u64,
        tags: Vec<Tag>,
        cx: &mut Context<Self>,
    ) {
        let has_card = match self.mode {
            SavedMode::Bookmarks => self.bookmarks.iter().any(|entry| entry.id == id),
            SavedMode::History => self.history.iter().any(|entry| entry.id == id),
            SavedMode::Offline => false,
            SavedMode::Favorites => self
                .favorites
                .as_ref()
                .and_then(|state| state.result.as_ref())
                .is_some_and(|page| page.result.iter().any(|item| item.id == id)),
        };
        if has_card && self.artist_lookup.remember(id, tags) {
            cx.notify();
        }
    }
    /// Обновляет данные после возврата из деталей.
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = &self.favorites {
            self.load_favorites(state.page, cx);
            return;
        }
        self.bookmarks = store::load_bookmarks();
        self.history = store::load_history();
        self.fetch_missing_artists(cx);
        cx.notify();
    }

    fn fetch_missing_artists(&mut self, cx: &mut Context<Self>) {
        let entries: Vec<_> = match self.mode {
            SavedMode::Offline => return,
            SavedMode::Favorites => return self.fetch_favorite_tags(cx),
            SavedMode::Bookmarks => self
                .bookmarks
                .iter()
                .map(|entry| (entry.id, entry.tags.is_none()))
                .collect(),
            SavedMode::History => self
                .history
                .iter()
                .map(|entry| (entry.id, entry.tags.is_none()))
                .collect(),
        };
        let downloads = self.downloads.read(cx);
        let ids = entries
            .into_iter()
            .filter(|(id, missing)| {
                *missing
                    && downloads.gallery(*id).is_none()
                    && self.artist_lookup.get(*id).is_none()
            })
            .map(|(id, _)| id)
            .collect();
        let delay = self.artist_lookup.retry_delay();
        self.artist_lookup.clear_error();
        let api = self.api.clone();
        self.artist_task = cx.spawn(async move |this, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            ArtistLookup::fetch(ids, &api, &this, |view| &mut view.artist_lookup, cx).await;
        });
        cx.notify();
    }

    fn fetch_favorite_tags(&mut self, cx: &mut Context<Self>) {
        let ids = self.tag_cache.missing(
            self.favorites
                .iter()
                .filter_map(|state| state.result.as_ref())
                .flat_map(|page| &page.result)
                .flat_map(|item| item.tag_ids.iter().copied()),
        );
        let delay = self.artist_lookup.retry_delay();
        self.artist_lookup.clear_error();
        let api = self.api.clone();
        self.artist_task = cx.spawn(async move |this, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            for batch in ids.chunks(100) {
                let result = ArtistLookup::with_retry(
                    async || api.tags_by_ids(batch).await,
                    cx.background_executor(),
                )
                .await;
                let keep_going = this
                    .update(cx, |view, cx| {
                        let keep_going = match result {
                            Ok(tags) => {
                                view.tag_cache.remember(batch, tags);
                                true
                            }
                            Err(error) => {
                                view.artist_lookup.set_error(error);
                                false
                            }
                        };
                        cx.notify();
                        keep_going
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        });
        cx.notify();
    }

    /// Удаляет закладку (кнопка сердечко на карточке).
    fn remove_bookmark(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Err(err) = store::remove_bookmark(id) {
            tracing::warn!(%err, "не удалось удалить закладку");
        }
        self.bookmarks = store::load_bookmarks();
        self.fetch_missing_artists(cx);
    }
}

impl Render for SavedView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);

        let header = h_flex()
            .p_4()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("saved-back")
                    .label(tr("← Назад"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child(self.mode.title()),
            );

        let header = header.when(self.mode == SavedMode::Offline, |el| {
            let d = self.downloads.read(cx);
            el.when(!d.running.is_empty(), |e| {
                e.child(div().text_sm().child(tr_format!(
                    "Загружается: {}",
                    "Downloading: {}",
                    d.running.len()
                )))
            })
            .when(d.delete_error.is_some(), |e| {
                e.child(div().text_color(palette.error).child(tr("Ошибка удаления")))
            })
        });
        let header = header.when(self.mode == SavedMode::Bookmarks, |el| {
            el.child(
                Button::new("bookmarks-export")
                    .label(tr("Экспорт JSON"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let prompt = cx.prompt_for_paths(PathPromptOptions {
                            files: false,
                            directories: true,
                            multiple: false,
                            prompt: Some(tr_static("Выбрать папку для экспорта закладок").into()),
                        });
                        let entries = this.bookmarks.clone();
                        cx.spawn(async move |this, cx| {
                            let result = match prompt.await {
                                Ok(Ok(Some(paths))) => paths
                                    .into_iter()
                                    .next()
                                    .map(|dir| {
                                        std::fs::write(
                                            dir.join("nh-rs-bookmarks.json"),
                                            serde_json::to_vec_pretty(&entries).unwrap_or_default(),
                                        )
                                    })
                                    .transpose(),
                                _ => return,
                            };
                            let _ = this.update(cx, |_, cx| {
                                if let Err(error) = result {
                                    tracing::warn!(%error, "не удалось экспортировать закладки");
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    })),
            )
            .child(
                Button::new("bookmarks-import")
                    .label(tr("Импорт JSON"))
                    .on_click(cx.listener(|_this, _, _, cx| {
                        let prompt = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: Some(tr_static("Выбрать JSON закладок").into()),
                        });
                        cx.spawn(async move |this, cx| {
                            let path = match prompt.await {
                                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                                _ => return,
                            };
                            let result = path
                                .ok_or_else(|| std::io::Error::other("не выбран файл"))
                                .and_then(std::fs::read)
                                .and_then(|bytes| {
                                    serde_json::from_slice::<Vec<BookmarkEntry>>(&bytes)
                                        .map_err(std::io::Error::other)
                                })
                                .and_then(store::import_bookmarks);
                            let _ = this.update(cx, |view, cx| {
                                if let Err(error) = result {
                                    tracing::warn!(%error, "не удалось импортировать закладки");
                                }
                                view.bookmarks = store::load_bookmarks();
                                view.fetch_missing_artists(cx);
                                cx.notify();
                            });
                        })
                        .detach();
                    })),
            )
        });
        let width = super::shelf::content_width(window, cx);
        let body = self.render_grid(width, palette, cx);
        let account_controls = self.favorites.as_ref().map(|state| {
            let page = state.page;
            let requested = state.requested;
            let pages = state
                .result
                .as_ref()
                .and_then(|result| result.num_pages)
                .unwrap_or(page)
                .max(1);
            let busy = state.task.is_some();
            h_flex()
                .px_4()
                .pb_2()
                .gap_2()
                .flex_wrap()
                .child(
                    Button::new("favorites-prev")
                        .label(tr("←"))
                        .disabled(busy || page <= 1)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.load_favorites(page.saturating_sub(1).max(1), cx)
                        })),
                )
                .child(format!("{page} / {pages}"))
                .child(
                    Button::new("favorites-next")
                        .label(tr("→"))
                        .disabled(busy || page >= pages)
                        .on_click(
                            cx.listener(move |view, _, _, cx| view.load_favorites(page + 1, cx)),
                        ),
                )
                .child(
                    Button::new("favorites-refresh")
                        .label(tr_static(if busy {
                            "Загрузка…"
                        } else {
                            "Обновить"
                        }))
                        .disabled(busy)
                        .on_click(
                            cx.listener(move |view, _, _, cx| view.load_favorites(requested, cx)),
                        ),
                )
                .when_some(state.error.as_ref(), |row, error| {
                    row.child(
                        div()
                            .text_sm()
                            .text_color(palette.error)
                            .child(error.user_message()),
                    )
                })
        });
        v_flex()
            .size_full()
            .child(header.flex_shrink_0())
            .children(account_controls)
            .when_some(
                self.artist_lookup.error().map(ApiError::user_message),
                |view, message| {
                    view.child(super::artists::error_notice(
                        message,
                        cx.listener(|this, _, _, cx| this.fetch_missing_artists(cx)),
                        cx,
                    ))
                },
            )
            .child(body)
    }
}

impl SavedView {
    /// Одинаковые размеры, прокрутка и отложенная загрузка для обоих разделов.
    fn render_grid(&self, width: Pixels, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let downloads = self.downloads.read(cx);
        let tags = |id, saved: &[Tag]| {
            downloads.gallery(id).map_or_else(
                || self.artist_lookup.get(id).unwrap_or(saved).to_vec(),
                |g| g.tags.clone(),
            )
        };
        let offline: Vec<_> = if self.mode == SavedMode::Offline {
            self.downloads
                .read(cx)
                .entries
                .iter()
                .map(|e| {
                    (
                        e.gallery.id,
                        e.gallery.display_title().to_owned(),
                        e.thumbnail(),
                        e.gallery.pages.len() as u32,
                        e.saved_at,
                    )
                })
                .collect()
        } else {
            vec![]
        };
        let entries: Vec<_> = match self.mode {
            SavedMode::Offline => offline
                .iter()
                .map(|(id, title, thumb, count, date)| {
                    (
                        *id,
                        title.as_str(),
                        Some(thumb.as_str()),
                        *count,
                        *date,
                        None,
                        downloads
                            .gallery(*id)
                            .map(|g| g.tags.clone())
                            .unwrap_or_default(),
                    )
                })
                .collect(),
            SavedMode::Bookmarks => self
                .bookmarks
                .iter()
                .map(|e| {
                    (
                        e.id,
                        e.title.as_str(),
                        e.thumbnail.as_deref(),
                        e.num_pages,
                        e.added_at,
                        None,
                        tags(e.id, e.tags.as_deref().unwrap_or(&e.artists)),
                    )
                })
                .collect(),
            SavedMode::History => self
                .history
                .iter()
                .map(|e| {
                    (
                        e.id,
                        e.title.as_str(),
                        e.thumbnail.as_deref(),
                        e.num_pages,
                        e.updated_at,
                        Some(e.last_page),
                        tags(e.id, e.tags.as_deref().unwrap_or(&e.artists)),
                    )
                })
                .collect(),
            SavedMode::Favorites => self
                .favorites
                .iter()
                .filter_map(|state| state.result.as_ref())
                .flat_map(|page| &page.result)
                .map(|gallery| {
                    (
                        gallery.id,
                        gallery.display_title(),
                        gallery.thumbnail.as_deref(),
                        gallery.num_pages,
                        0,
                        None,
                        self.artist_lookup.get(gallery.id).map_or_else(
                            || self.tag_cache.tags(&gallery.tag_ids),
                            |tags| tags.to_vec(),
                        ),
                    )
                })
                .collect(),
        };
        if entries.is_empty() {
            let hint = match self.mode {
                SavedMode::Offline if self.downloads.read(cx).loading => "Загрузка…",
                SavedMode::Offline => {
                    "Здесь появятся работы, скачанные кнопкой «Скачать для оффлайн»."
                }
                SavedMode::Bookmarks => {
                    "Нажмите сердечко на обложке, чтобы добавить работу в закладки."
                }
                SavedMode::Favorites => match &self.favorites {
                    None => "Войдите с API-ключом, чтобы открыть избранное nhentai.",
                    Some(state) if state.task.is_some() => "Загрузка…",
                    Some(state) if state.error.is_some() => "Не удалось загрузить список.",
                    Some(_) => "Избранное nhentai пока пусто.",
                },
                SavedMode::History => {
                    "История чтения пуста. Откройте галерею, чтобы она появилась здесь."
                }
            };
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(palette.text_secondary)
                .child(tr_static(hint))
                .into_any_element();
        }
        let grid_padding = scaled_px(16., cx);
        let grid_gap = scaled_px(8., cx);
        let (columns, width) = super::shelf::grid_geometry(
            width - grid_padding * 2.,
            grid_gap,
            scaled_px(120., cx),
            GRID_COLUMNS,
        );
        let height = (width * 1.4).clamp(scaled_px(52., cx), scaled_px(240., cx));
        let rows = entries.chunks(columns).map(|entries| {
            h_flex()
                .items_start()
                .gap(grid_gap)
                .children(entries.iter().map(
                    |&(id, title, thumbnail, pages, timestamp, last, ref tags)| {
                        let artists: Vec<_> =
                            tags.iter().filter(|tag| tag.is_artist()).cloned().collect();
                        let date = (self.mode != SavedMode::Favorites)
                            .then(|| store::format_unix_date(timestamp));
                        let info = last.map_or_else(
                            || tr_format!("{pages} стр.", "{pages} pp."),
                            |page| tr_format!("Стр. {page}", "Page {page}"),
                        );
                        div()
                            .relative()
                            .id(("saved-card", id))
                            .group("offline-card")
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(format!(
                                "{title} — {info}{}",
                                date.as_ref()
                                    .map_or_else(String::new, |date| format!(", {date}"))
                            ))
                            .when_some(last, |e, page| {
                                e.child(super::shelf::progress(page, pages, cx))
                            })
                            .tab_index(0)
                            .w(width)
                            .flex_shrink_0()
                            .rounded_md()
                            .overflow_hidden()
                            .bg(palette.surface)
                            .hover(|el| el.bg(palette.elevated))
                            .child(
                                self.previews
                                    .render_history(id, thumbnail, width, height, cx),
                            )
                            .child(
                                v_flex()
                                    .px_1()
                                    .py_1()
                                    .text_xs()
                                    .child(super::components::gallery_title(title.to_owned()))
                                    .when(!artists.is_empty(), |row| {
                                        row.child(super::artists::links(
                                            artists,
                                            false,
                                            |view, tag| view.tag_clicked = Some(tag),
                                            cx,
                                        ))
                                    })
                                    .child(
                                        div()
                                            .truncate()
                                            .text_color(palette.text_secondary)
                                            .child(info),
                                    )
                                    .children(date.map(|date| {
                                        div()
                                            .truncate()
                                            .text_color(palette.text_secondary)
                                            .child(date)
                                    }))
                                    .child(card_tags::render(
                                        tags,
                                        self.expanded_tags.contains(&id),
                                        3,
                                        |view, tag| view.tag_clicked = Some(tag),
                                        move |view| {
                                            card_tags::toggle_expanded(&mut view.expanded_tags, id)
                                        },
                                        cx,
                                    )),
                            )
                            .when(self.mode == SavedMode::Offline, |el| {
                                el.child(
                                    div()
                                        .id(("offline-remove", id))
                                        .absolute()
                                        .top_1()
                                        .right_1()
                                        .invisible()
                                        .group_hover("offline-card", |style| style.visible())
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .bg(palette.accent.opacity(0.82))
                                        .text_color(gpui::white())
                                        .hover(|e| e.bg(palette.accent_hover.opacity(0.94)))
                                        .role(Role::Button)
                                        .aria_label(tr("Удалить оффлайн-копию"))
                                        .child(tr("Удалить"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            Downloads::confirm_remove(
                                                &this.downloads,
                                                id,
                                                window,
                                                cx,
                                            );
                                        })),
                                )
                            })
                            .when(self.mode == SavedMode::Bookmarks, |el| {
                                el.child(
                                    h_flex()
                                        .id(("saved-remove", id))
                                        .absolute()
                                        .right_1()
                                        .top_1()
                                        .size(rems(1.625))
                                        .justify_center()
                                        .rounded_full()
                                        .bg(palette.surface)
                                        .text_color(palette.accent)
                                        .role(Role::Button)
                                        .aria_label(tr("Убрать из избранного"))
                                        .tab_index(0)
                                        .tooltip(|window, cx| {
                                            gpui_component::tooltip::Tooltip::new(tr_static(
                                                "Убрать из избранного",
                                            ))
                                            .build(window, cx)
                                        })
                                        .child(super::shelf::icon(super::shelf::FILLED, cx))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.remove_bookmark(id, cx)
                                        }))
                                        .on_key_down(cx.listener(
                                            move |this, event: &KeyDownEvent, _, cx| {
                                                if matches!(
                                                    event.keystroke.key.as_str(),
                                                    "enter" | "space"
                                                ) {
                                                    cx.stop_propagation();
                                                    this.remove_bookmark(id, cx)
                                                }
                                            },
                                        )),
                                )
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.open_gallery(id, cx)))
                            .on_key_down(cx.listener(
                                move |this, event: &KeyDownEvent, window, cx| {
                                    if this.mode == SavedMode::Offline
                                        && event.keystroke.key == "delete"
                                    {
                                        Downloads::confirm_remove(&this.downloads, id, window, cx);
                                    } else if matches!(
                                        event.keystroke.key.as_str(),
                                        "enter" | "space"
                                    ) {
                                        this.open_gallery(id, cx);
                                    }
                                },
                            ))
                    },
                ))
        });
        div()
            .id("saved-grid")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .p(grid_padding)
                    .gap(grid_gap)
                    .children(rows),
            )
            .into_any_element()
    }

    fn open_gallery(&mut self, id: u64, cx: &mut Context<Self>) {
        self.open = Some(id);
        cx.notify();
    }
}
