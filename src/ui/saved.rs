//! Экран «Избранное / История» (§3 `AGENTS.md`, этап 8a).
//!
//! Данные — локальное хранилище ([`crate::store`]): закладки и история
//! чтения читаются из `data_dir` при создании экрана. Клик по карточке
//! фиксирует [`open`](SavedView::take_open) — AppView открывает галерею
//! (экран Details); у закладок есть «Удалить». Вкладки режимов —
//! [`SavedMode`]: «Избранное» и «История».
//!
//! Флаги `open`/`back` забирает AppView (паттерн §6.2: notify → take).

use crate::ui::scale::scaled_px;

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::{h_flex, v_flex};

use crate::api::ApiHandle;
use crate::images::ImageLoaderHandle;
use crate::offline::Downloads;
use crate::store::{self, BookmarkEntry, HistoryEntry};
use crate::ui::previews::Previews;
use crate::ui::theme::{Palette, current_palette};

const GRID_COLUMNS: usize = 10;

/// Режим экрана: список закладок или история чтения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMode {
    /// Избранное (закладки).
    Bookmarks,
    /// История чтения.
    History,
    /// Полные локальные копии.
    Offline,
}

impl SavedMode {
    /// Заголовок экрана.
    pub fn title(self) -> &'static str {
        match self {
            Self::Bookmarks => "Избранное",
            Self::History => "История",
            Self::Offline => "Оффлайн",
        }
    }
}

/// Экран «Избранное / История».
pub struct SavedView {
    mode: SavedMode,
    bookmarks: Vec<BookmarkEntry>,
    history: Vec<HistoryEntry>,
    previews: Previews,
    downloads: Entity<Downloads>,
    /// Выбрана галерея (AppView забирает через `take_open`).
    open: Option<u64>,
    tag_clicked: Option<crate::api::Tag>,
    /// Запрошен возврат (AppView забирает через `take_back`).
    back: bool,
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
        if mode == SavedMode::Offline {
            cx.observe(&downloads, |_, _, cx| cx.notify()).detach();
        }
        Self {
            downloads,
            mode,
            bookmarks: store::load_bookmarks(),
            history: store::load_history(),
            previews: Previews::new(loader, cx).with_history_lookup(api),
            open: None,
            tag_clicked: None,
            back: false,
        }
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
    /// Обновляет данные после возврата из деталей.
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.bookmarks = store::load_bookmarks();
        self.history = store::load_history();
        cx.notify();
    }

    /// Удаляет закладку (кнопка сердечко на карточке).
    fn remove_bookmark(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Err(err) = store::remove_bookmark(id) {
            tracing::warn!(%err, "не удалось удалить закладку");
        }
        self.bookmarks = store::load_bookmarks();
        cx.notify();
    }
}

impl Render for SavedView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);

        let header = h_flex()
            .p_4()
            .items_center()
            .gap_2()
            .child(
                Button::new("saved-back")
                    .label("← Назад")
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
                e.child(
                    div()
                        .text_sm()
                        .child(format!("Загружается: {}", d.running.len())),
                )
            })
            .when(d.delete_error.is_some(), |e| {
                e.child(div().text_color(palette.error).child("Ошибка удаления"))
            })
        });
        let body = self.render_grid(super::shelf::content_width(window, cx), palette, cx);
        v_flex()
            .size_full()
            .child(header.flex_shrink_0())
            .child(body)
    }
}

impl SavedView {
    /// Одинаковые размеры, прокрутка и отложенная загрузка для обоих разделов.
    fn render_grid(&self, width: Pixels, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let downloads = self.downloads.read(cx);
        let authors = |id, saved: &[crate::api::Tag]| {
            downloads
                .gallery(id)
                .map_or_else(|| saved.to_vec(), |g| g.artists())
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
                        title,
                        Some(thumb.as_str()),
                        *count,
                        *date,
                        None,
                        downloads
                            .gallery(*id)
                            .map(|g| g.artists())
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
                        &e.title,
                        e.thumbnail.as_deref(),
                        e.num_pages,
                        e.added_at,
                        None,
                        authors(e.id, &e.artists),
                    )
                })
                .collect(),
            SavedMode::History => self
                .history
                .iter()
                .map(|e| {
                    (
                        e.id,
                        &e.title,
                        e.thumbnail.as_deref(),
                        e.num_pages,
                        e.updated_at,
                        Some(e.last_page),
                        authors(e.id, &e.artists),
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
                    "Нажмите сердечко на обложке, чтобы добавить работу в избранное."
                }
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
                .child(hint)
                .into_any_element();
        }
        let grid_padding = scaled_px(16., cx);
        let grid_gap = scaled_px(8., cx);
        let columns = GRID_COLUMNS
            .min((width / scaled_px(96., cx)) as usize)
            .max(3);
        let width = ((width - grid_padding * 2. - grid_gap * (columns - 1) as f32)
            / columns as f32)
            .max(px(1.));
        let height = (width * 1.4).clamp(scaled_px(52., cx), scaled_px(240., cx));
        let rows = entries.chunks(columns).map(|entries| {
            h_flex()
                .items_start()
                .gap(grid_gap)
                .children(entries.iter().map(
                    |&(id, title, thumbnail, pages, timestamp, last, ref artists)| {
                        let date = store::format_unix_date(timestamp);
                        let info = last
                            .map_or_else(|| format!("{pages} стр."), |page| format!("Стр. {page}"));
                        div()
                            .relative()
                            .id(("saved-card", id))
                            .group("offline-card")
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(format!("{title} — {info}, {date}"))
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
                                    .child(div().truncate().child(title.clone()))
                                    .when(!artists.is_empty(), |row| {
                                        row.child(super::artists::links(
                                            artists.clone(),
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
                                    .child(
                                        div()
                                            .truncate()
                                            .text_color(palette.text_secondary)
                                            .child(date),
                                    ),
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
                                        .aria_label("Удалить оффлайн-копию")
                                        .child("Удалить")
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
                                        .aria_label("Убрать из избранного")
                                        .tab_index(0)
                                        .tooltip(|window, cx| {
                                            gpui_component::tooltip::Tooltip::new(
                                                "Убрать из избранного",
                                            )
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
            .child(v_flex().p(grid_padding).gap(grid_gap).children(rows))
            .into_any_element()
    }

    fn open_gallery(&mut self, id: u64, cx: &mut Context<Self>) {
        self.open = Some(id);
        cx.notify();
    }
}
