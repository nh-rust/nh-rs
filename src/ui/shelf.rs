//! Навигация «Полки» и общие размеры рабочей области.
use super::{previews::Previews, saved::SavedMode, theme::current_palette};
use crate::ui::scale::scaled_px;
use crate::{AppView, Screen, store::HistoryEntry};

use gpui::prelude::*;
use gpui::*;
use gpui_component::tooltip::Tooltip;
use gpui_component::{Icon, Sizable, h_flex, v_flex};

fn bar_width(width: Pixels, cx: &App) -> Pixels {
    if width < scaled_px(1000., cx) {
        scaled_px(68., cx)
    } else {
        (width * 0.17).clamp(scaled_px(212., cx), scaled_px(250., cx))
    }
}

/// Ширина контента с учётом свёрнутой или полной панели.
pub(super) fn content_width(window: &Window, cx: &App) -> Pixels {
    let width = window.viewport_size().width;
    (width - bar_width(width, cx)).max(px(1.))
}

macro_rules! glyph {
    ($name:ident, $path:literal) => {
        pub(super) const $name: &[u8] = concat!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="black" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8"><path d=""#, $path, r#""/></svg>"#).as_bytes();
    };
}

glyph!(
    COMPACT,
    "M3 3h4v4H3zM10 3h4v4h-4zM17 3h4v4h-4zM3 10h4v4H3zM10 10h4v4h-4zM17 10h4v4h-4zM3 17h4v4H3zM10 17h4v4h-4zM17 17h4v4h-4z"
);
glyph!(DOWNLOAD, "M12 3v12m-5-5 5 5 5-5M3 15v5h18v-5");
glyph!(GRID, "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z");
glyph!(
    HEART,
    "M12 21 3.6 12.5C-2 6 6 0 12 6.5 18 0 26 6 20.4 12.5Z"
);
glyph!(CLOCK, "M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v6l4 2");
glyph!(BELL, "M4 17h16l-2-4V9A6 6 0 0 0 6 9v4zM10 20q2 3 4 0");
glyph!(TAG, "M3 3h9l10 10-9 9L3 12ZM8 7a1 1 0 1 0 .01 0");
glyph!(SORT, "M4 5h12M4 11h8M4 17h5M18 9v12l-3-3m3 3 3-3");
glyph!(
    GEAR,
    "M10 2h4l1 3 3-1 3 4-2 2v4l2 2-3 4-3-1-1 3h-4l-1-3-3 1-3-4 2-2v-4L3 8l3-4 3 1zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0"
);
glyph!(BOOK, "M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14");
const BRAND:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36" width="36" height="36"><path d="M2 9L8 6V30L2 33ZM10 5L16 2V26L10 29ZM20 2L26 5V29L20 26ZM28 6L34 9V33L28 30Z"/></svg>"#;
pub(super) const FILLED:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M12 21 3.6 12.5C-2 6 6 0 12 6.5 18 0 26 6 20.4 12.5Z"/></svg>"#;

pub(super) fn icon(data: &'static [u8], cx: &App) -> Icon {
    Icon::default().data(data).with_size(scaled_px(19., cx))
}

/// Миниатюра последнего чтения принадлежит оболочке, а не экрану каталога.
pub(crate) struct Shelf {
    previews: Previews,
    pub(crate) recent: Option<HistoryEntry>,
}
impl Shelf {
    pub(crate) fn new(loader: crate::images::ImageLoaderHandle, cx: &Context<AppView>) -> Self {
        Self {
            previews: Previews::new(loader, cx),
            recent: crate::store::load_history().into_iter().next(),
        }
    }
    pub(crate) fn update_recent(&mut self, entry: HistoryEntry, cx: &mut App) {
        self.previews.clear(cx);
        self.recent = Some(entry);
    }
}

pub(super) fn progress(page: usize, total: u32, cx: &App) -> Div {
    let p = current_palette(cx);
    div()
        .w_full()
        .h_1()
        .rounded_full()
        .overflow_hidden()
        .bg(p.border)
        .child(
            div()
                .h_full()
                .bg(p.accent)
                .w(relative((page as f32 / total.max(1) as f32).min(1.))),
        )
}

impl AppView {
    pub(crate) fn sidebar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = current_palette(cx);
        let width = bar_width(window.viewport_size().width, cx);
        let compact = width == scaled_px(68., cx);
        let selected = if self.screen == Screen::Details {
            self.details_origin
        } else {
            self.screen
        };
        let saved = self.saved.as_ref().map(|view| view.read(cx).mode());
        let item = |id: &'static str,
                    label: &'static str,
                    glyph: &'static [u8],
                    active: bool,
                    action: fn(&mut Self, &mut Context<Self>)| {
            h_flex()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .tab_index(0)
                .cursor_pointer()
                .w_full()
                .h_11()
                .flex_shrink_0()
                .rounded_lg()
                .gap_3()
                .text_sm()
                .when(compact, |e| {
                    e.justify_center()
                        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
                })
                .when(!compact, |e| e.px_3())
                .text_color(p.text_secondary)
                .hover(|e| e.bg(p.elevated).text_color(p.text))
                .when(active, |e| {
                    e.bg(p.accent_muted)
                        .text_color(p.text)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .child(icon(glyph, cx).when(active, |i| i.text_color(p.accent_hover)))
                .when(!compact, |e| e.child(label))
                .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        action(this, cx)
                    }
                }))
        };
        let logo = h_flex()
            .id("app-home")
            .role(Role::Button)
            .aria_label("На главную")
            .cursor_pointer()
            .tab_index(0)
            .tooltip(|window, cx| Tooltip::new("На главную").build(window, cx))
            .gap_2()
            .h(rems(3.5))
            .flex_shrink_0()
            .mb_4()
            .when(compact, |e| e.justify_center())
            .when(!compact, |e| e.px_3())
            .child(
                icon(BRAND, cx)
                    .with_size(scaled_px(34., cx))
                    .text_color(p.accent),
            )
            .when(!compact, |e| {
                e.child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .child("nh-rs"),
                )
            })
            .on_click(cx.listener(|this, _, _, cx| this.go_home(cx)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    this.go_home(cx)
                }
            }));
        let mut bar = v_flex()
            .id("shelf")
            .w(width)
            .h_full()
            .flex_shrink_0()
            .bg(p.surface)
            .border_r_1()
            .border_color(p.border)
            .overflow_y_scroll()
            .px(if compact {
                scaled_px(10., cx)
            } else {
                scaled_px(16., cx)
            })
            .py_4()
            .gap_1()
            .child(logo)
            .child(item(
                "shelf-library",
                "Каталог",
                GRID,
                selected == Screen::Library,
                Self::return_to_library,
            ))
            .child(item(
                "shelf-bookmarks",
                "Избранное",
                HEART,
                selected == Screen::Saved && saved == Some(SavedMode::Bookmarks),
                |app, cx| app.open_saved(SavedMode::Bookmarks, cx),
            ))
            .child(item(
                "shelf-history",
                "История",
                CLOCK,
                selected == Screen::Saved && saved == Some(SavedMode::History),
                |app, cx| app.open_saved(SavedMode::History, cx),
            ))
            .child(item(
                "shelf-offline",
                "Оффлайн",
                DOWNLOAD,
                selected == Screen::Saved && saved == Some(SavedMode::Offline),
                |app, cx| app.open_saved(SavedMode::Offline, cx),
            ))
            .child(item(
                "shelf-followed",
                "Подписки",
                BELL,
                selected == Screen::Followed,
                Self::open_followed,
            ))
            .child(item(
                "shelf-tags",
                "Теги",
                TAG,
                selected == Screen::Tags,
                Self::open_tags,
            ))
            .child(div().flex_1().min_h_4());
        if let Some(entry) = &self.shelf.recent {
            let id = entry.id;
            let page = entry.last_page;
            let title = format!("Продолжить: {} · стр. {}", entry.title, page);
            let resume = h_flex()
                .id("shelf-resume")
                .role(Role::Button)
                .aria_label(title.clone())
                .tab_index(0)
                .cursor_pointer()
                .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
                .flex_shrink_0()
                .gap_2()
                .mb_2()
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.background)
                .hover(|e| e.border_color(p.accent_hover))
                .when(compact, |e| e.py_1().justify_center())
                .when(!compact, |e| e.p_2())
                .child(if entry.thumbnail.is_some() {
                    self.shelf.previews.render(
                        entry.thumbnail.as_deref(),
                        scaled_px(36., cx),
                        scaled_px(52., cx),
                        cx,
                    )
                } else {
                    div()
                        .w_9()
                        .h(rems(3.25))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(BOOK, cx).text_color(p.accent))
                })
                .when(!compact, |e| {
                    e.child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .text_xs()
                            .child(
                                div()
                                    .text_color(p.text_secondary)
                                    .child(format!("Продолжить · {page}")),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.title.clone()),
                            )
                            .child(progress(page, entry.num_pages, cx)),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| this.resume_gallery(id, page, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        this.resume_gallery(id, page, cx)
                    }
                }));
            bar = bar.child(resume);
        }
        bar.child(item(
            "shelf-settings",
            "Настройки",
            GEAR,
            selected == Screen::Settings,
            Self::open_settings,
        ))
    }
}
