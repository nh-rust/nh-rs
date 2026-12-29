//! Навигация «Полки» и общие размеры рабочей области.
use crate::ui::i18n::tr_format;
use std::time::{Duration, Instant};

use super::{previews::Previews, saved::SavedMode, theme::current_palette};
use crate::ui::i18n::{tr, tr_static};
use crate::ui::scale::scaled_px;
use crate::{AppView, Screen, store::HistoryEntry};

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::tooltip::Tooltip;
use gpui_component::{Icon, Sizable, h_flex, v_flex};

struct SidebarMode(bool);

impl Global for SidebarMode {}

pub(super) fn set_sidebar_compact(compact: bool, cx: &mut App) {
    cx.set_global(SidebarMode(compact));
    cx.refresh_windows();
}

fn compact_sidebar(width: Pixels, cx: &App) -> bool {
    cx.try_global::<SidebarMode>()
        .map(|mode| mode.0)
        .unwrap_or(width < scaled_px(1000., cx))
}

fn blend(from: Pixels, to: Pixels, openness: f32) -> Pixels {
    from + (to - from) * openness
}

fn bar_width(width: Pixels, openness: f32, cx: &App) -> Pixels {
    let expanded = (width * 0.17)
        .clamp(scaled_px(212., cx), scaled_px(250., cx))
        .min(width * 0.42);
    blend(scaled_px(68., cx), expanded, openness)
}

#[derive(Default)]
struct SidebarWidth(std::cell::Cell<Option<(WindowId, Pixels)>>);
impl Global for SidebarWidth {}

/// Ширина контента с учётом свёрнутой или полной панели.
pub(super) fn content_width(window: &Window, cx: &App) -> Pixels {
    let width = window.viewport_size().width;
    let sidebar = cx
        .try_global::<SidebarWidth>()
        .and_then(|width| width.0.get())
        .and_then(|(id, width)| (id == window.window_handle().window_id()).then_some(width));
    let sidebar =
        sidebar.unwrap_or_else(|| bar_width(width, f32::from(!compact_sidebar(width, cx)), cx));
    (width - sidebar).max(px(1.))
}

/// Вычисляет число колонок и ширину ячейки с учётом всех промежутков.
pub(super) fn grid_geometry(
    width: Pixels,
    gap: Pixels,
    target: Pixels,
    max_columns: usize,
) -> (usize, Pixels) {
    let width = width.max(px(1.));
    let columns = (((width + gap) / (target + gap)) as usize).clamp(1, max_columns);
    let cell = ((width - gap * (columns - 1) as f32) / columns as f32).max(px(1.));
    (columns, cell)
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
glyph!(TRENDING, "m3 17 6-6 4 4 8-8m-6 0h6v6");
glyph!(
    HEART,
    "M12 21 3.6 12.5C-2 6 6 0 12 6.5 18 0 26 6 20.4 12.5Z"
);
glyph!(CLOCK, "M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v6l4 2");
glyph!(BOOKMARK, "M6 3h12v18l-6-4-6 4z");
glyph!(BELL, "M4 17h16l-2-4V9A6 6 0 0 0 6 9v4zM10 20q2 3 4 0");
glyph!(TAG, "M3 3h9l10 10-9 9L3 12ZM8 7a1 1 0 1 0 .01 0");
glyph!(
    USER,
    "M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0z"
);
glyph!(SORT, "M4 5h12M4 11h8M4 17h5M18 9v12l-3-3m3 3 3-3");
glyph!(
    GEAR,
    "M10 2h4l1 3 3-1 3 4-2 2v4l2 2-3 4-3-1-1 3h-4l-1-3-3 1-3-4 2-2v-4L3 8l3-4 3 1zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0"
);
glyph!(BOOK, "M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14");
glyph!(COLLAPSE, "M15 4v16M10 9l-4 3 4 3");
glyph!(EXPAND, "M9 4v16m5-11 4 3-4 3");
const BRAND:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 36 36" width="36" height="36"><path d="M2 9L8 6V30L2 33ZM10 5L16 2V26L10 29ZM20 2L26 5V29L20 26ZM28 6L34 9V33L28 30Z"/></svg>"#;
pub(super) const FILLED:&[u8]=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M12 21 3.6 12.5C-2 6 6 0 12 6.5 18 0 26 6 20.4 12.5Z"/></svg>"#;

pub(super) fn icon(data: &'static [u8], cx: &App) -> Icon {
    Icon::default().data(data).with_size(scaled_px(19., cx))
}

/// Миниатюра последнего чтения принадлежит оболочке, а не экрану каталога.
pub(crate) struct Shelf {
    previews: Previews,
    pub(crate) recent: Option<HistoryEntry>,
    openness: Option<SidebarMotion>,
}

struct SidebarMotion {
    from: f32,
    to: f32,
    started: Instant,
}

impl SidebarMotion {
    const DURATION: Duration = Duration::from_millis(220);

    fn value(&self, now: Instant) -> f32 {
        let t = (now.saturating_duration_since(self.started).as_secs_f32()
            / Self::DURATION.as_secs_f32())
        .min(1.);
        self.from + (self.to - self.from) * (t * t * (3. - 2. * t))
    }
}

impl Shelf {
    pub(crate) fn new(
        loader: crate::images::ImageLoaderHandle,
        recent: Option<HistoryEntry>,
        cx: &Context<AppView>,
    ) -> Self {
        Self {
            previews: Previews::new(loader, cx),
            recent,
            openness: None,
        }
    }
    pub(crate) fn update_recent(&mut self, entry: HistoryEntry, cx: &mut App) {
        self.previews.clear(cx);
        self.recent = Some(entry);
    }

    fn animate(&mut self, compact: bool, window: &Window, cx: &mut App) -> f32 {
        let target = f32::from(!compact);
        let now = cx.background_executor().now();
        let value = self
            .openness
            .as_ref()
            .map_or(target, |motion| motion.value(now));
        if cx.reduce_motion() {
            self.openness = None;
            return target;
        }
        if self
            .openness
            .as_ref()
            .is_none_or(|motion| motion.to != target)
        {
            self.openness = Some(SidebarMotion {
                from: value,
                to: target,
                started: now,
            });
        }
        if value != target {
            // Content grids use the same width as the sidebar on every frame.
            window.request_animation_frame();
        }
        value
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
    pub(crate) fn sidebar(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = current_palette(cx);
        let compact = compact_sidebar(window.viewport_size().width, cx);
        let openness = self.shelf.animate(compact, window, cx);
        let width = bar_width(window.viewport_size().width, openness, cx);
        if cx.try_global::<SidebarWidth>().is_none() {
            cx.set_global(SidebarWidth::default());
        }
        cx.global::<SidebarWidth>()
            .0
            .set(Some((window.window_handle().window_id(), width)));
        let label_opacity = ((openness - 0.25) / 0.75).max(0.);
        let outer_padding = scaled_px(10. + 6. * openness, cx);
        let item_padding = scaled_px(14. - 2. * openness, cx);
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
                .aria_label(tr_static(label))
                .tab_index(0)
                .cursor_pointer()
                .w_full()
                .h_11()
                .flex_shrink_0()
                .overflow_hidden()
                .rounded_lg()
                .gap_3()
                .text_sm()
                .when(compact, |e| {
                    e.tooltip(move |window, cx| Tooltip::new(tr_static(label)).build(window, cx))
                })
                .px(item_padding)
                .text_color(p.text_secondary)
                .hover(|e| e.bg(hover_color(p.elevated, p.text)).text_color(p.text))
                .when(active, |e| {
                    e.bg(p.active_item_bg)
                        .text_color(p.text)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .child(
                    div()
                        .flex_shrink_0()
                        .debug_selector(move || format!("{id}-icon"))
                        .child(icon(glyph, cx).when(active, |i| i.text_color(p.accent))),
                )
                .when(label_opacity > 0., |e| {
                    e.child(
                        div()
                            .truncate()
                            .opacity(label_opacity)
                            .child(tr_static(label)),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        action(this, cx)
                    }
                }))
        };
        let logo = h_flex()
            .id("app-home")
            .debug_selector(|| "sidebar-logo".into())
            .role(Role::Button)
            .aria_label(tr_static("На главную"))
            .cursor_pointer()
            .tab_index(0)
            .tooltip(move |window, cx| Tooltip::new(tr_static("На главную")).build(window, cx))
            .gap_2()
            .h(rems(3.5))
            .min_w_0()
            .w(width - outer_padding * 2. - scaled_px(36. * openness + 1., cx))
            .pl(blend(scaled_px(6., cx), item_padding, openness))
            .overflow_hidden()
            .child(
                div().debug_selector(|| "sidebar-logo-icon".into()).child(
                    icon(BRAND, cx)
                        .with_size(scaled_px(34., cx))
                        .text_color(p.accent),
                ),
            )
            .when(label_opacity > 0., |e| {
                e.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .opacity(label_opacity)
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .child(tr("nh-rs")),
                )
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.go_home(cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    this.go_home(cx)
                }
            }));
        let toggle_label = if compact {
            tr_static("Развернуть панель")
        } else {
            tr_static("Свернуть панель")
        };
        let toggle = Button::new("sidebar-collapse")
            .icon(icon(if compact { EXPAND } else { COLLAPSE }, cx))
            .ghost()
            .accessibility_label(toggle_label)
            .tooltip(toggle_label)
            .on_click(cx.listener(move |_, _, _, cx| {
                set_sidebar_compact(!compact, cx);
            }));
        let brand = div()
            .w_full()
            .flex_shrink_0()
            .mb_4()
            .relative()
            .h(scaled_px(92. - 36. * openness, cx))
            .child(logo)
            .child(
                div()
                    .absolute()
                    .top(scaled_px(56. - 44. * openness, cx))
                    .right(scaled_px(7. * (1. - openness), cx))
                    .debug_selector(|| "sidebar-toggle".into())
                    .child(toggle),
            );
        let mut bar = v_flex()
            .id("shelf-navigation")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .gap_1()
            .child(item(
                "shelf-library",
                "Каталог",
                GRID,
                selected == Screen::Library,
                Self::return_to_library,
            ))
            .child(item(
                "shelf-popular",
                "Популярно сейчас",
                TRENDING,
                selected == Screen::Popular,
                Self::open_popular,
            ))
            .child(item(
                "shelf-bookmarks",
                "Закладки",
                BOOKMARK,
                selected == Screen::Saved && saved == Some(SavedMode::Bookmarks),
                |app, cx| app.open_saved(SavedMode::Bookmarks, cx),
            ))
            .child(item(
                "shelf-favorites",
                "Избранное",
                HEART,
                selected == Screen::Saved && saved == Some(SavedMode::Favorites),
                |app, cx| app.open_saved(SavedMode::Favorites, cx),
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
            let title = tr_format!(
                "Продолжить: {} · стр. {}",
                "Continue: {} · page {}",
                entry.title,
                page
            );
            let resume = h_flex()
                .id("shelf-resume")
                .role(Role::Button)
                .aria_label(title.clone())
                .tab_index(0)
                .cursor_pointer()
                .tooltip(move |window, cx| {
                    Tooltip::new(title.clone())
                        .max_w(rems(26.))
                        .whitespace_normal()
                        .build(window, cx)
                })
                .flex_shrink_0()
                .gap_2()
                .mb_2()
                .rounded_lg()
                .border_1()
                .border_color(p.border)
                .bg(p.background)
                .hover(|e| e.border_color(p.accent_hover))
                .p_2()
                .overflow_hidden()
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
                .when(label_opacity > 0., |e| {
                    e.child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .opacity(label_opacity)
                            .gap_1()
                            .text_xs()
                            .child(
                                div()
                                    .text_color(p.text_secondary)
                                    .child(format!("{} · {page}", tr("Продолжить"))),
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
        bar = bar
            .when(self.account_key.is_some(), |bar| {
                bar.child(item(
                    "shelf-profile",
                    "Профиль",
                    USER,
                    selected == Screen::Profile,
                    Self::open_profile,
                ))
            })
            .child(item(
                "shelf-settings",
                "Настройки",
                GEAR,
                selected == Screen::Settings,
                Self::open_settings,
            ));
        v_flex()
            .debug_selector(|| "sidebar-panel".into())
            .w(width)
            .h_full()
            .flex_shrink_0()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .px(outer_padding)
            .py_4()
            .child(brand)
            .child(bar)
    }
}

fn hover_color(base: gpui::Hsla, text: gpui::Hsla) -> gpui::Hsla {
    gpui::Hsla {
        h: base.h + (text.h - base.h) * 0.08,
        s: base.s + (text.s - base.s) * 0.08,
        l: base.l + (text.l - base.l) * 0.08,
        a: base.a + (text.a - base.a) * 0.08,
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use crate::AppView;
    use crate::api::mock::MockMangaApi;
    use crate::images::ImageLoader;
    use crate::settings::{SecretBackend, Settings};
    use gpui::{AppContext, Context, Entity, IntoElement, Modifiers, Render, Window, px, size};

    struct Content(Entity<AppView>);

    // A real history entry would schedule a CDN preview on GPUI's test executor.
    fn sidebar_app(cx: &mut Context<AppView>) -> AppView {
        let settings = Settings {
            secret_backend: SecretBackend::Session,
            ..Settings::default()
        };
        let loader = ImageLoader::for_tests(vec!["http://127.0.0.1:1".into()], 0, None);
        AppView::with_resources(
            settings,
            Arc::new(MockMangaApi::new()),
            Arc::new(loader),
            None,
            None,
            cx,
        )
    }

    impl Render for Content {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.0
                .update(cx, |view, cx| view.sidebar(window, cx).into_any_element())
        }
    }

    #[gpui::test]
    fn sidebar_toggle_has_its_own_click_area(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let (_, cx) = cx.add_window_view(|_, cx| Content(cx.new(sidebar_app)));
        cx.simulate_resize(size(px(1440.), px(800.)));
        for compact in [false, true, false] {
            cx.update(|window, app| {
                let _ = window.draw(app);
            });
            let logo = cx.debug_bounds("sidebar-logo").unwrap();
            let toggle = cx.debug_bounds("sidebar-toggle").unwrap();
            if compact {
                assert!(logo.bottom() <= toggle.top());
            } else {
                assert!(logo.right() <= toggle.left());
                let logo_icon = cx.debug_bounds("sidebar-logo-icon").unwrap();
                let catalog_icon = cx.debug_bounds("shelf-library-icon").unwrap();
                assert_eq!(logo_icon.left(), catalog_icon.left());
            }
            cx.simulate_click(toggle.center(), Modifiers::none());
        }
    }

    #[gpui::test]
    fn sidebar_reflows_through_intermediate_widths_and_honors_reduce_motion(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|_, cx| Content(cx.new(sidebar_app)));
        cx.simulate_resize(size(px(1440.), px(800.)));
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, app| {
                let _ = window.draw(app);
            })
        };
        let width =
            |cx: &mut gpui::VisualTestContext| cx.debug_bounds("sidebar-panel").unwrap().size.width;
        let content = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, app| super::content_width(window, app))
        };
        let click = |cx: &mut gpui::VisualTestContext| {
            let position = cx.debug_bounds("sidebar-toggle").unwrap().center();
            cx.simulate_click(position, Modifiers::none());
        };
        draw(cx);
        let expanded = width(cx);
        click(cx);
        draw(cx);
        assert_eq!(width(cx), expanded);
        cx.executor().advance_clock(Duration::from_millis(110));
        draw(cx);
        let middle = width(cx);
        assert!(px(68.) < middle && middle < expanded);
        let measured_sidebar = px(1440.) - content(cx);
        assert!((middle - px(1.)..=middle + px(1.)).contains(&measured_sidebar));
        click(cx);
        draw(cx);
        assert_eq!(width(cx), middle);
        cx.executor().advance_clock(Duration::from_millis(220));
        draw(cx);
        assert_eq!(width(cx), expanded);
        cx.update(|_, app| app.set_reduce_motion(true));
        click(cx);
        draw(cx);
        assert_eq!(width(cx), px(68.));
    }
}
