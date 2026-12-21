//! Экран «Избранное / История» (§3 `AGENTS.md`, этап 8a).
//!
//! Данные — локальное хранилище ([`crate::store`]): закладки и история
//! чтения читаются из `data_dir` при создании экрана. Клик по строке
//! фиксирует [`open`](SavedView::take_open) — AppView открывает галерею
//! (экран Details); у закладок есть «Удалить». Вкладки режимов —
//! [`SavedMode`]: «Избранное» и «История».
//!
//! Флаги `open`/`back` забирает AppView (паттерн §6.2: notify → take).

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};

use crate::store::{self, BookmarkEntry, HistoryEntry};
use crate::ui::theme::{Palette, current_palette};

/// Режим экрана: список закладок или история чтения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMode {
    /// Избранное (закладки).
    Bookmarks,
    /// История чтения.
    History,
}

impl SavedMode {
    /// Заголовок экрана.
    pub fn title(self) -> &'static str {
        match self {
            Self::Bookmarks => "Избранное",
            Self::History => "История",
        }
    }
}

/// Экран «Избранное / История».
pub struct SavedView {
    mode: SavedMode,
    bookmarks: Vec<BookmarkEntry>,
    history: Vec<HistoryEntry>,
    /// Выбрана галерея (AppView забирает через `take_open`).
    open: Option<u64>,
    /// Запрошен возврат (AppView забирает через `take_back`).
    back: bool,
}

impl SavedView {
    /// Создаёт экран и читает данные хранилища (локальные файлы — быстро,
    /// синхронно; битый файл уже обработан [`crate::store`]).
    pub fn new(mode: SavedMode) -> Self {
        Self {
            mode,
            bookmarks: store::load_bookmarks(),
            history: store::load_history(),
            open: None,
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

    /// Переключает режим («Избранное» / «История») и перечитывает данные.
    fn switch_mode(&mut self, mode: SavedMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.bookmarks = store::load_bookmarks();
        self.history = store::load_history();
    }

    /// Удаляет закладку (кнопка «Удалить» в строке списка).
    fn remove_bookmark(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Err(err) = store::remove_bookmark(id) {
            tracing::warn!(%err, "не удалось удалить закладку");
        }
        self.bookmarks = store::load_bookmarks();
        cx.notify();
    }
}

impl Render for SavedView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(div().text_lg().child(self.mode.title()))
            // Прокладка: переключатели режимов прижаты к правому краю.
            .child(div().flex_1())
            .child(
                Button::new("saved-mode-bookmarks")
                    .label("Избранное")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.switch_mode(SavedMode::Bookmarks);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("saved-mode-history")
                    .label("История")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.switch_mode(SavedMode::History);
                        cx.notify();
                    })),
            );

        let body = match self.mode {
            SavedMode::Bookmarks => self.render_bookmarks(palette, cx),
            SavedMode::History => self.render_history(palette, cx),
        };

        v_flex().size_full().child(header).child(body)
    }
}

impl SavedView {
    /// Список закладок: «название · N страниц» + «Удалить».
    fn render_bookmarks(&self, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.bookmarks.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(palette.text_secondary)
                        .child("Пока нет закладок. Добавьте галерею в избранное на её странице."),
                )
                .into_any_element();
        }
        let rows = self
            .bookmarks
            .iter()
            .map(|entry| {
                let id = entry.id;
                div()
                    .cursor_pointer()
                    .id(("saved-bookmark-row", id))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .hover(|el| el.bg(palette.elevated))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().flex_1().child(entry.title.clone()))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(palette.text_secondary)
                                    .child(format!("{} стр.", entry.num_pages)),
                            )
                            .child(
                                Button::new(format!("saved-remove-{id}"))
                                    .label("Удалить")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_bookmark(id, cx);
                                    })),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open = Some(id);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        div()
            .flex_1()
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .gap_0()
            .p_4()
            .children(rows)
            .into_any_element()
    }

    /// Список истории: «название · стр. N · дата».
    fn render_history(&self, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        if self.history.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div().text_sm().text_color(palette.text_secondary).child(
                        "История чтения пуста. Откройте галерею, чтобы она появилась здесь.",
                    ),
                )
                .into_any_element();
        }
        let rows = self
            .history
            .iter()
            .map(|entry| {
                let id = entry.id;
                div()
                    .cursor_pointer()
                    .id(("saved-history-row", id))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .hover(|el| el.bg(palette.elevated))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().flex_1().child(entry.title.clone()))
                            .child(div().text_sm().text_color(palette.text_secondary).child(
                                format!(
                                    "стр. {} · {}",
                                    entry.last_page,
                                    store::format_unix_date(entry.updated_at)
                                ),
                            )),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open = Some(id);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        div()
            .flex_1()
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .gap_0()
            .p_4()
            .children(rows)
            .into_any_element()
    }
}
