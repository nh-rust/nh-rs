//! Экран Reader (§8 `AGENTS.md`, этап 5): чтение галереи.
//!
//! Вертикальная виртуализированная прокрутка страниц: список — нативный
//! [`gpui::list`] + [`ListState`] (виртуализация из коробки);
//! высота каждой страницы известна заранее из `PageInfo.width/height` —
//! плейсхолдер резервирует место, скролл не прыгает (§8).
//!
//! Загрузка страниц — через [`ImageLoaderHandle`](crate::images::ImageLoader):
//! кэш память → диск → сеть с ротацией зеркал. Предзагрузка следующих
//! [`PRELOAD_PAGES`](const.PRELOAD_PAGES) страниц (§8: по умолчанию 3)
//! запускается из обработчика прокрутки и из отрисовки видимых элементов;
//! дедупликация — таблица задач `loading`. Блокирующие части (декодирование,
//! дисковый кэш) выполняются пулом `background_executor` (§7), reqwest-фьючерсы
//! — через [`async_compat::Compat`] (у исполнителя GPUI нет tokio-контекста);
//! результат применяется на главном потоке. Ридер владеет задачами загрузки
//! и отменяет их при смене диапазона или освобождении экрана.
//!
//! Навигация: Details → «Читать» → Reader → «Назад» → Details. Флаги
//! `back`/`read` забирает AppView (паттерн §6.2: notify → take).
//!
//! Этап 8a: ридер может открыться с заданной страницы («Продолжить со
//! стр. N» из истории чтения — якорь прокрутки списка); при выходе
//! AppView записывает посещённую страницу в историю чтения
//! ([`crate::store`], [`history_entry`](ReaderView::history_entry)).
//!
//! Этап 8b (§8): два режима чтения — вертикальная прокрутка (как раньше)
//! и постраничный (одна страница, кнопки «‹ Назад» / «Далее ›», предзагрузка
//! текущей ±1). Режим и RTL — поля [`ReaderMode`] и `reader_rtl` в
//! `settings.toml`; переключатели в шапке применяются сразу и сохраняются
//! ([`Settings::save_reader_settings`]). RTL в
//! постраничном режиме меняет порядок кнопок и стороны подсвеченных зон
//! листания; в прокрутке направление не меняется (см. `docs/USER_GUIDE.md`).

use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::{Icon, IconName, h_flex, v_flex};

use crate::api::models::{Gallery, PageInfo};
use crate::images::{DecodedImage, ImageLoaderHandle};
use crate::settings::{ReaderMode, Settings, ThemeSetting};
use crate::ui::settings::SaveNotice;
use crate::ui::theme::{Palette, current_palette};

/// Страниц к предзагрузке за видимой областью (§8: по умолчанию 3).
const PRELOAD_PAGES: usize = 3;

/// Страниц к предзагрузке при первом показе (первый экран).
const INITIAL_PRELOAD: usize = 4;

/// Запас измеряемой области над/под видимой (px): соседние страницы
/// измеряются заранее, прокрутка не дёргается.
const LIST_OVERDRAW: Pixels = px(600.);

/// Высота плейсхолдера, если размеры страницы неизвестны (px).
const FALLBACK_PAGE_HEIGHT: Pixels = px(800.);

/// Use the same neutral AMOLED colors for the reader controls in every theme.
pub(crate) fn reading_palette() -> Palette {
    Palette::selected(ThemeSetting::Amoled)
}

/// Apply the reading palette to a button without changing the window's theme.
pub(crate) fn style_reading_button(button: Button, focus: bool, cx: &App) -> Button {
    if !focus {
        return button;
    }
    let palette = reading_palette();
    button
        .custom(
            ButtonCustomVariant::new(cx)
                .color(palette.border)
                .foreground(palette.text)
                .hover(palette.surface)
                .active(palette.elevated),
        )
        .outline()
}

/// Keep the configured page tint, but leave the black margins untouched in reading focus.
fn page_tint(image: Arc<RenderImage>, tint: Hsla, reading_focus: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let bounds = if reading_focus {
                ObjectFit::Contain.get_bounds(bounds, image.size(0))
            } else {
                bounds
            };
            window.paint_quad(fill(bounds, tint.opacity(0.08)));
        },
    )
    .absolute()
    .inset_0()
}

/// Содержимое одной страницы списка: загруженное изображение, ошибка
/// загрузки или плейсхолдер «загружается».
enum PageContent {
    /// Изображение декодировано (кэш ридера).
    Image(Arc<DecodedImage>),
    /// Загрузка завершилась ошибкой (сообщение для пользователя).
    Error(&'static str),
    /// Не загружено (плейсхолдер нужной высоты, §8).
    Loading,
}

/// Экран Reader: страницы галереи с предзагрузкой.
pub struct ReaderView {
    gallery: Gallery,
    loader: ImageLoaderHandle,
    list_state: ListState,
    /// Индекс → декодированное изображение.
    pages: HashMap<usize, Arc<DecodedImage>>,
    /// Индекс → сообщение об ошибке загрузки (для пользователя).
    errors: HashMap<usize, &'static str>,
    /// Удаление задачи также отменяет ожидание фоновой загрузки.
    loading: HashMap<usize, Task<()>>,
    /// Текущая страница (1-based) — индикатор в шапке.
    current_page: usize,
    pub(crate) finished: bool,
    /// Режим чтения (этап 8b): прокрутка или постранично.
    mode: ReaderMode,
    /// RTL-режим (этап 8b): в постраничном режиме разворачивает порядок
    /// кнопок навигации.
    rtl: bool,
    page_tint_enabled: bool,
    reading_focus: bool,
    save_notice: Option<SaveNotice>,
}

impl ReaderView {
    pub(crate) fn window_title(&self) -> String {
        tr_format!(
            "Страница {} из {}",
            "Page {} of {}",
            self.current_page,
            self.gallery.pages.len()
        )
    }

    /// Создаёт экран для загруженной галереи.
    ///
    /// `loader` — общий загрузчик изображений (AppView создаёт один на
    /// приложение). `start_page` — страница (1-based), с которой открывается
    /// ридер: «Продолжить со стр. N» из истории чтения (этап 8a); `0` и `1` —
    /// первая страница. Режим, RTL и оттенок страниц берутся из одного
    /// снимка [`Settings`], прочитанного вызывающим кодом.
    /// Предзагрузка первой пачки страниц запускается сразу вокруг стартовой
    /// страницы (в постраничном режиме — текущая ±1).
    pub fn new(
        gallery: Gallery,
        loader: ImageLoaderHandle,
        start_page: usize,
        settings: &Settings,
        cx: &mut Context<Self>,
    ) -> Self {
        let mode = settings.reader_mode;
        let count = gallery.pages.len();
        let list_state = ListState::new(count, ListAlignment::Top, LIST_OVERDRAW);
        // Индекс стартовой страницы: «Продолжить со стр. N» (этап 8a). За
        // пределами списка — первая страница.
        let start = start_page.saturating_sub(1).min(count.saturating_sub(1));
        let mut view = Self {
            gallery,
            loader: loader.clone(),
            list_state: list_state.clone(),
            pages: HashMap::new(),
            errors: HashMap::new(),
            loading: HashMap::new(),
            current_page: start + 1,
            finished: false,
            mode,
            rtl: settings.reader_rtl,
            page_tint_enabled: settings.page_tint_enabled,
            reading_focus: false,
            save_notice: None,
        };
        view.setup_scroll_handler(cx);
        // Открытие с заданной страницы: якорь прокрутки к пункту списка —
        // список резолвит его при первом layout (страницы выше якоря не
        // рендерятся, прокрутка не «прыгает»). В постраничном режиме список
        // не рендерится — якорь не нужен.
        if start > 0 && mode == ReaderMode::Continuous {
            view.list_state.scroll_to(ListOffset {
                item_ix: start,
                offset_in_item: px(0.),
            });
        }
        // Первичная предзагрузка вокруг стартовой страницы.
        match mode {
            ReaderMode::Continuous => {
                let end = start.saturating_add(INITIAL_PRELOAD).min(count);
                view.schedule_preload(start..end, cx);
            }
            ReaderMode::Page => view.preload_page_mode(start, cx),
        }
        view
    }

    /// Текущая страница (1-based) — для записи истории чтения при выходе.
    pub fn current_page(&self) -> usize {
        self.current_page
    }

    /// Whether the reader is dimming its controls and surrounding interface.
    pub(crate) fn reading_focus(&self) -> bool {
        self.reading_focus
    }

    /// Toggle reading focus without rebuilding the list or changing its position.
    pub(crate) fn toggle_reading_focus(&mut self, cx: &mut Context<Self>) {
        self.reading_focus = !self.reading_focus;
        cx.notify();
    }

    /// Снимок для истории и быстрого возврата к чтению.
    pub fn history_entry(&self) -> crate::store::HistoryEntry {
        crate::store::HistoryEntry {
            id: self.gallery.id,
            title: self.gallery.display_title().to_owned(),
            num_pages: self.gallery.num_pages.max(self.gallery.pages.len() as u32),
            last_page: self.current_page(),
            thumbnail: self.gallery.preview_path().map(str::to_owned),
            artists: self.gallery.artists(),
            tags: Some(self.gallery.tags.clone()),
            updated_at: crate::store::now_secs(),
        }
    }

    /// Подписывает обработчик прокрутки: обновляет текущую страницу и
    /// предзагружает видимую область + [`PRELOAD_PAGES`] впереди.
    fn setup_scroll_handler(&self, cx: &Context<Self>) {
        let weak = cx.weak_entity();
        self.list_state
            .set_scroll_handler(move |event, _window, cx| {
                weak.update(cx, |view, cx| {
                    let page = event.visible_range.start.saturating_add(1);
                    let changed = view.current_page != page;
                    view.current_page = page;
                    view.schedule_preload(event.visible_range.clone(), cx);
                    if changed {
                        cx.notify();
                    }
                })
                .ok();
            });
    }

    /// Предыдущая страница (постраничный режим, этап 8b).
    pub fn go_prev(&mut self, cx: &mut Context<Self>) {
        self.goto_page(self.current_page.saturating_sub(1), cx);
    }

    /// Следующая страница (постраничный режим, этап 8b).
    pub fn go_next(&mut self, cx: &mut Context<Self>) {
        if self.mode == ReaderMode::Page && self.current_page == self.gallery.pages.len() {
            self.finished = true;
            cx.notify();
            return;
        }
        self.goto_page(self.current_page + 1, cx);
    }

    /// Переход на страницу (1-based) с клампингом границ и предзагрузкой
    /// соседних страниц в постраничном режиме.
    fn goto_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let page = page.clamp(1, self.gallery.pages.len().max(1));
        if page == self.current_page {
            return;
        }
        self.current_page = page;
        if self.mode == ReaderMode::Page {
            self.preload_page_mode(page - 1, cx);
        }
        cx.notify();
    }

    /// Страниц к предзагрузке вокруг текущей в постраничном режиме: текущая
    /// ±1 (этап 8b). Чистая функция — юнит-тестируемая.
    fn page_mode_preload(ix: usize, count: usize) -> Range<usize> {
        ix.saturating_sub(1)..(ix + 2).min(count)
    }

    /// Остальные изображения при необходимости снова доступны через общий кэш.
    fn retain_range(&mut self, range: Range<usize>) {
        self.pages.retain(|ix, _| range.contains(ix));
        self.loading.retain(|ix, _| range.contains(ix));
    }

    /// Предзагрузка постраничного режима: текущая страница ±1 (этап 8b).
    fn preload_page_mode(&mut self, ix: usize, cx: &mut Context<Self>) {
        let count = self.gallery.pages.len();
        let range = Self::page_mode_preload(ix, count);
        self.retain_range(range.clone());
        for ix in range {
            self.spawn_load(ix, cx);
        }
    }

    /// Переключает режим чтения (этап 8b): применяется сразу и сохраняется
    /// в `settings.toml`. При переходе в постраничный режим запускается
    /// предзагрузка текущей страницы ±1; при возврате к прокрутке список
    /// якорится на текущую страницу (не сбрасывается на первую).
    pub fn set_mode(&mut self, mode: ReaderMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.save_notice = Some(SaveNotice::from_result(Settings::save_reader_settings(
            mode, self.rtl,
        )));
        match mode {
            ReaderMode::Page => {
                let ix = self.current_page.saturating_sub(1);
                self.preload_page_mode(ix, cx);
            }
            ReaderMode::Continuous => {
                if self.current_page > 1 {
                    self.list_state.scroll_to(ListOffset {
                        item_ix: self.current_page - 1,
                        offset_in_item: px(0.),
                    });
                }
                self.schedule_preload(self.current_page.saturating_sub(1)..self.current_page, cx);
            }
        }
        cx.notify();
    }

    /// Переключает RTL-режим (этап 8b): сохраняется в `settings.toml`.
    /// В прокрутке направление не проявляется — влияет только на порядок
    /// кнопок постраничного режима.
    pub fn set_rtl(&mut self, rtl: bool, cx: &mut Context<Self>) {
        self.rtl = rtl;
        self.save_notice = Some(SaveNotice::from_result(Settings::save_reader_settings(
            self.mode, rtl,
        )));
        cx.notify();
    }

    /// Предзагружает страницы видимой области + [`PRELOAD_PAGES`] впереди.
    fn schedule_preload(&mut self, visible: Range<usize>, cx: &mut Context<Self>) {
        let count = self.gallery.pages.len();
        let end = visible
            .end
            .min(count)
            .saturating_add(PRELOAD_PAGES)
            .min(count);
        // Не выгружаем предыдущую страницу при небольших движениях назад.
        self.retain_range(visible.start.saturating_sub(1)..end);
        for ix in visible.start..end {
            self.spawn_load(ix, cx);
        }
    }

    /// Запускает загрузку одной страницы (дедупликация через `loading`).
    ///
    /// Блокирующие части (декодирование, диск) выполняются пулом
    /// `background_executor` (§7), применение результата — на главном
    /// потоке. Уже начатый синхронный вызов декодера может завершиться.
    fn spawn_load(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.pages.contains_key(&ix)
            || self.errors.contains_key(&ix)
            || self.loading.contains_key(&ix)
        {
            return;
        }
        let Some(page) = self.gallery.pages.get(ix) else {
            return;
        };
        let path = page.path.clone();
        let loader = self.loader.clone();
        let task = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            // Тяжёлая часть (сеть, декодирование, диск) — в фоновом пуле.
            // reqwest-фьючерс обернут в [`async_compat::Compat`] (§7): у
            // исполнителя GPUI нет tokio-контекста, Compat входит в него на
            // каждом poll (тот же приём, что в `api::client`).
            let result = cx
                .background_executor()
                .spawn(async_compat::Compat::new(async move {
                    loader.load(&path).await
                }))
                .await;
            this.update(cx, |view, cx| {
                view.loading.remove(&ix);
                match result {
                    Ok(decoded) => {
                        view.pages.insert(ix, decoded);
                    }
                    Err(err) => {
                        view.errors.insert(ix, err.user_message_key());
                    }
                }
                cx.notify();
            })
            .ok();
        });
        self.loading.insert(ix, task);
    }
}

impl Render for ReaderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.gallery.pages.len();
        let current = self.current_page;
        let list_state = self.list_state.clone();
        let weak = cx.weak_entity();
        let mode = self.mode;
        let rtl = self.rtl;
        let reading_focus = self.reading_focus;
        let palette = if reading_focus {
            reading_palette()
        } else {
            current_palette(cx)
        };
        let style_button = |button| style_reading_button(button, reading_focus, cx);

        let header = h_flex()
            .px_4()
            .py_2()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(div().text_sm().child(tr_format!(
                "Стр. {current} / {total}",
                "Page {current} / {total}"
            )))
            .child(
                super::components::gallery_title(self.gallery.display_title())
                    .flex_1()
                    .text_sm()
                    .text_color(palette.text_secondary),
            )
            // Режим чтения (этап 8b): применяется сразу и сохраняется.
            .child(style_button(
                Button::new("reader-mode")
                    .label(tr_static(match mode {
                        ReaderMode::Continuous => "Режим: прокрутка",
                        ReaderMode::Page => "Режим: постранично",
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = match this.mode {
                            ReaderMode::Continuous => ReaderMode::Page,
                            ReaderMode::Page => ReaderMode::Continuous,
                        };
                        this.set_mode(next, cx);
                    })),
            ))
            // RTL (этап 8b): влияет только на порядок кнопок постраничного
            // режима (в прокрутке направление не проявляется).
            .child(style_button(
                Button::new("reader-rtl")
                    .label(tr_static(if rtl { "RTL: вкл" } else { "RTL: выкл" }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_rtl(!this.rtl, cx);
                    })),
            ));

        // Тело (этап 8b): прокрутка — виртуализированный список;
        // постранично — одна страница + кнопки навигации.
        let body: AnyElement = if total == 0 {
            div()
                .px_4()
                .py_2()
                .text_color(palette.text_secondary)
                .child(tr("У галереи нет доступных страниц."))
                .into_any_element()
        } else {
            match mode {
                ReaderMode::Continuous => list(list_state, move |ix, window, cx| {
                    render_page(ix, window, cx, &weak)
                })
                .flex_1()
                .min_h_0()
                .w_full()
                .into_any_element(),
                ReaderMode::Page => {
                    let page = self.render_current_page(cx);
                    let nav = self.render_nav_bar(cx);
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .h_full()
                                .overflow_hidden()
                                .child(page)
                                .children(self.page_turn_zone(false, cx))
                                .children(self.page_turn_zone(true, cx)),
                        )
                        .child(nav)
                        .into_any_element()
                }
            }
        };

        v_flex()
            .size_full()
            .when(reading_focus, |el| {
                el.bg(palette.reader_bg).text_color(palette.text)
            })
            .child(
                header
                    .flex_shrink_0()
                    .when(reading_focus, |el| el.bg(palette.elevated)),
            )
            .when_some(self.save_notice, |el, notice| {
                el.child(
                    div()
                        .px_4()
                        .when(reading_focus, |el| el.bg(palette.elevated))
                        .child(if reading_focus {
                            notice.render_with_color(palette.text_secondary)
                        } else {
                            notice.render(cx)
                        }),
                )
            })
            .child(body)
    }
}

impl ReaderView {
    fn page_turn_zone(&self, right: bool, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let next = right != self.rtl;
        let available = if next {
            !self.gallery.pages.is_empty()
        } else {
            self.current_page > 1
        };
        available.then(|| {
            let palette = current_palette(cx);
            let highlight = linear_gradient(
                if right { 270. } else { 90. },
                linear_color_stop(palette.accent.opacity(0.44), 0.),
                linear_color_stop(palette.accent.opacity(0.08), 1.),
            );
            div()
                .id(if right {
                    "reader-right-zone"
                } else {
                    "reader-left-zone"
                })
                .absolute()
                .top_0()
                .bottom_0()
                .w(relative(0.18))
                .when(right, |el| el.right_0())
                .when(!right, |el| el.left_0())
                .flex()
                .items_center()
                .justify_center()
                .when(!self.reading_focus, |el| el.bg(highlight.opacity(0.55)))
                .cursor_pointer()
                .role(Role::Button)
                .aria_label(tr_static(
                    if next && self.current_page == self.gallery.pages.len() {
                        "К карточке манги"
                    } else if next {
                        "Следующая страница"
                    } else {
                        "Предыдущая страница"
                    },
                ))
                .when(!self.reading_focus, |el| {
                    el.hover(|el| el.bg(highlight)).child(
                        div()
                            .size_8()
                            .rounded_full()
                            .bg(palette.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(if right {
                                    IconName::ChevronRight
                                } else {
                                    IconName::ChevronLeft
                                })
                                .text_color(palette.on_accent),
                            ),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if next {
                        this.go_next(cx);
                    } else {
                        this.go_prev(cx);
                    }
                }))
        })
    }

    /// Текущая страница в постраничном режиме (этап 8b): изображение
    /// (вписано в область — у `Img` `ObjectFit::Contain` по умолчанию),
    /// ошибка с «Повторить» или плейсхолдер загрузки.
    fn render_current_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let ix = self.current_page.saturating_sub(1);
        // Страница вне диапазона (повреждённый кэш) — пустая область.
        if self.gallery.pages.get(ix).is_none() {
            return div().into_any_element();
        }
        let theme = current_palette(cx);
        let focus = self.reading_focus;
        let palette = if focus { reading_palette() } else { theme };

        if let Some(decoded) = self.pages.get(&ix).cloned() {
            return div()
                .bg(palette.reader_bg)
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .relative()
                        .size_full()
                        .flex()
                        .child(
                            img(decoded.image.clone())
                                .size_full()
                                .object_fit(ObjectFit::Contain),
                        )
                        .when(self.page_tint_enabled, |el| {
                            el.child(page_tint(decoded.image.clone(), theme.page_tint, focus))
                        }),
                )
                .into_any_element();
        }
        if let Some(&message) = self.errors.get(&ix) {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(if focus {
                            palette.text_secondary
                        } else {
                            palette.error
                        })
                        .child(tr_static(message)),
                )
                .child(style_reading_button(
                    Button::new("reader-page-retry")
                        .label(tr("Повторить"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.errors.remove(&ix);
                            this.spawn_load(ix, cx);
                            cx.notify();
                        })),
                    focus,
                    cx,
                ))
                .into_any_element();
        }
        // Загружается: запустить загрузку текущей страницы (дедупликация
        // внутри `spawn_load`) и показать плейсхолдер.
        self.spawn_load(ix, cx);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(tr_format!(
                        "Страница {} — загружается…",
                        "Loading page {}…",
                        ix + 1
                    )),
            )
            .into_any_element()
    }

    /// Кнопки навигации постраничного режима (этап 8b). RTL разворачивает
    /// порядок («справа налево»); границы клампятся в `goto_page`.
    fn render_nav_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let prev = Button::new("reader-prev")
            .label(tr("‹ Назад"))
            .on_click(cx.listener(|this, _, _, cx| this.go_prev(cx)));
        let next = Button::new("reader-next")
            .label(tr(if self.current_page == self.gallery.pages.len() {
                "К карточке манги"
            } else {
                "Далее ›"
            }))
            .on_click(cx.listener(|this, _, _, cx| this.go_next(cx)));
        let prev = style_reading_button(prev, self.reading_focus, cx);
        let next = style_reading_button(next, self.reading_focus, cx);
        let mut bar = h_flex()
            .justify_center()
            .gap_2()
            .px_4()
            .py_2()
            .when(self.reading_focus, |el| el.bg(reading_palette().elevated));
        if self.rtl {
            bar = bar.child(next).child(prev);
        } else {
            bar = bar.child(prev).child(next);
        }
        bar.into_any_element()
    }
}

/// Отрисовка одной страницы списка: изображение, ошибка с «Повторить» или
/// плейсхолдер нужной высоты (§8: «плейсхолдеры нужной высоты»).
fn render_page(
    ix: usize,
    window: &mut Window,
    cx: &mut App,
    weak: &WeakEntity<ReaderView>,
) -> AnyElement {
    let viewport_width = window.viewport_size().width;
    let Some((height, content, reading_focus, tint_enabled)) = weak
        .read_with(cx, |view, _| {
            let page = view.gallery.pages.get(ix)?;
            let height = placeholder_height(page, viewport_width);
            let content = if let Some(decoded) = view.pages.get(&ix) {
                PageContent::Image(decoded.clone())
            } else if let Some(&message) = view.errors.get(&ix) {
                PageContent::Error(message)
            } else {
                PageContent::Loading
            };
            Some((height, content, view.reading_focus, view.page_tint_enabled))
        })
        .ok()
        .flatten()
    else {
        // Сущность освобождена или страницы нет — пустой элемент.
        return div().into_any_element();
    };

    let theme = current_palette(cx);
    let palette = if reading_focus {
        reading_palette()
    } else {
        theme
    };
    match content {
        PageContent::Image(decoded) => div()
            .h(height)
            .w_full()
            .bg(palette.reader_bg)
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(
                        img(decoded.image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    )
                    .when(tint_enabled, |el| {
                        el.child(page_tint(
                            decoded.image.clone(),
                            theme.page_tint,
                            reading_focus,
                        ))
                    }),
            )
            .into_any_element(),
        PageContent::Error(message) => {
            let retry_weak = weak.clone();
            div()
                .h(height)
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(if reading_focus {
                            palette.text_secondary
                        } else {
                            palette.error
                        })
                        .child(tr_static(message)),
                )
                .child(style_reading_button(
                    Button::new(format!("reader-retry-{ix}"))
                        .label(tr("Повторить"))
                        .on_click(move |_event, _window, cx| {
                            retry_weak
                                .update(cx, |view, cx| {
                                    view.errors.remove(&ix);
                                    view.spawn_load(ix, cx);
                                    cx.notify();
                                })
                                .ok();
                        }),
                    reading_focus,
                    cx,
                ))
                .into_any_element()
        }
        PageContent::Loading => {
            // Страница видна, но не загружена — запустить загрузку
            // (дедупликация внутри `spawn_load`). Покрывает прыжки по
            // скроллбару и изменение размера окна.
            weak.update(cx, |view, cx| view.spawn_load(ix, cx)).ok();
            div()
                .h(height)
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(palette.text_secondary)
                        .child(tr_format!(
                            "Страница {} — загружается…",
                            "Loading page {}…",
                            ix + 1
                        )),
                )
                .into_any_element()
        }
    }
}

/// Высота плейсхолдера страницы: пропорции `PageInfo` × ширина окна (§8:
/// «плейсхолдеры нужной высоты (чтобы не прыгал скролл)»). При неизвестных
/// размерах — [`FALLBACK_PAGE_HEIGHT`].
fn placeholder_height(page: &PageInfo, viewport_width: Pixels) -> Pixels {
    if page.width == 0 || page.height == 0 {
        return FALLBACK_PAGE_HEIGHT;
    }
    let ratio = page.height as f32 / page.width as f32;
    (viewport_width * ratio).max(px(1.))
}

#[cfg(test)]
mod tests {
    use super::{FALLBACK_PAGE_HEIGHT, ReaderMode, ReaderView, placeholder_height};
    use crate::api::mock::mock_gallery;
    use crate::api::models::PageInfo;
    use crate::images::ImageLoader;
    use crate::settings::{Settings, ThemeSetting};
    use crate::ui::theme::{Palette, set_palette};
    use gpui::{
        AppContext, Modifiers, TestAppContext, linear_color_stop, linear_gradient, point, px,
    };
    use std::sync::Arc;

    fn page_settings() -> Settings {
        Settings {
            reader_mode: ReaderMode::Page,
            ..Settings::default()
        }
    }

    fn page(width: u32, height: u32) -> PageInfo {
        PageInfo {
            number: 1,
            path: "galleries/000001/1.jpg".into(),
            width,
            height,
            thumbnail: None,
            thumbnail_width: None,
            thumbnail_height: None,
        }
    }

    /// Тестовые PNG-байты (однотонное изображение).
    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        use image::{DynamicImage, ImageFormat};
        let image = DynamicImage::new_rgb8(width, height);
        let mut buffer = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut buffer), ImageFormat::Png)
            .expect("encode png");
        buffer
    }

    /// Каталог тестового дискового кэша (уникален на тест, чистый).
    fn test_cache_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nh-rs-reader-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    /// Пропорции страницы сохраняются: высота = ширина окна × (h / w).
    #[test]
    fn placeholder_height_preserves_aspect_ratio() {
        // 1000×1500 при ширине окна 500 → высота 750.
        assert_eq!(placeholder_height(&page(1000, 1500), px(500.)), px(750.));
        // Широкая страница: 1500×1000 при 500 → ≈333.
        let wide = placeholder_height(&page(1500, 1000), px(500.));
        assert!(((px(333.)..=px(334.)).contains(&wide)), "wide={wide:?}");
    }

    /// Неизвестные размеры (0×0) — запасная высота, без паники/деления.
    #[test]
    fn placeholder_height_fallback_for_unknown_size() {
        assert_eq!(
            placeholder_height(&page(0, 0), px(500.)),
            FALLBACK_PAGE_HEIGHT
        );
        // Нулевая ширина окна не даёт отрицательной высоты.
        assert!(placeholder_height(&page(1000, 1500), px(0.)) >= px(0.));
    }

    /// Диапазон предзагрузки постраничного режима (этап 8b): текущая ±1,
    /// границы клампятся (чистая функция).
    #[test]
    fn page_mode_preload_range() {
        // Середина: ±1.
        assert_eq!(ReaderView::page_mode_preload(3, 10), 2..5);
        // Первая страница: только вперёд.
        assert_eq!(ReaderView::page_mode_preload(0, 10), 0..2);
        // Последняя: только назад.
        assert_eq!(ReaderView::page_mode_preload(9, 10), 8..10);
        // Одна страница всего.
        assert_eq!(ReaderView::page_mode_preload(0, 1), 0..1);
        // Пустой список: пустой диапазон, без паники.
        assert_eq!(ReaderView::page_mode_preload(0, 0), 0..0);
    }

    #[gpui::test]
    async fn page_edges_turn_pages_in_both_reading_directions(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let dir = test_cache_dir("page-edges");
        let loader = Arc::new(ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            1024 * 1024,
            Some(dir.clone()),
        ));
        let gallery = mock_gallery(42);
        for page in &gallery.pages {
            loader
                .seed_disk_cache_for_tests(&page.path, &png_bytes(8, 12))
                .unwrap();
        }

        let (view, cx) = cx.add_window_view(move |_, cx| {
            ReaderView::new(gallery, loader, 1, &page_settings(), cx)
        });
        let size = cx.update(|window, _| window.viewport_size());
        let left = point(px(8.), size.height * 0.5);
        let right = point(size.width - px(8.), size.height * 0.5);
        cx.simulate_click(right, Modifiers::default());
        assert_eq!(cx.update(|_, app| view.read(app).current_page()), 2);
        cx.simulate_click(left, Modifiers::default());
        assert_eq!(cx.update(|_, app| view.read(app).current_page()), 1);

        view.update(cx, |view, cx| {
            view.rtl = true;
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_click(left, Modifiers::default());
        assert_eq!(cx.update(|_, app| view.read(app).current_page()), 2);
        cx.simulate_click(right, Modifiers::default());
        assert_eq!(cx.update(|_, app| view.read(app).current_page()), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[gpui::test]
    fn reader_uses_theme_for_edges_and_amoled_for_focus(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let dir = test_cache_dir("page-edge-highlight");
        let loader = Arc::new(ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            1024 * 1024,
            Some(dir.clone()),
        ));
        let gallery = mock_gallery(42);
        for page in &gallery.pages {
            loader
                .seed_disk_cache_for_tests(&page.path, &png_bytes(8, 12))
                .unwrap();
        }
        let (view, cx) = cx.add_window_view(move |_, cx| {
            let settings = Settings {
                page_tint_enabled: false,
                ..page_settings()
            };
            let reader = ReaderView::new(gallery, loader, 1, &settings, cx);
            assert!(!reader.page_tint_enabled);
            reader
        });

        let themes = [
            ThemeSetting::Dark,
            ThemeSetting::Light,
            ThemeSetting::Amoled,
            ThemeSetting::Sepia,
            ThemeSetting::Midnight,
            ThemeSetting::Sakura,
            ThemeSetting::Matcha,
        ];
        let size = cx.update(|window, _| window.viewport_size());
        let center = point(size.width * 0.5, size.height * 0.5);
        let right_edge = point(size.width - px(8.), center.y);
        let backgrounds = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, app| {
                let _ = window.draw(app);
                window
                    .painted_quads()
                    .into_iter()
                    .map(|quad| quad.background)
                    .collect::<Vec<_>>()
            })
        };
        let edge_backgrounds = |cx: &mut gpui::VisualTestContext| {
            backgrounds(cx)
                .into_iter()
                .filter(|bg| bg.as_solid().is_none())
                .collect::<Vec<_>>()
        };
        let mut focus_backgrounds = None;
        for theme in themes {
            let palette = Palette::selected(theme);
            cx.update(|_, app| {
                gpui_component::Theme::change(crate::theme_mode(theme), None, app);
                set_palette(palette, app);
            });
            let highlight = linear_gradient(
                270.,
                linear_color_stop(palette.accent.opacity(0.44), 0.),
                linear_color_stop(palette.accent.opacity(0.08), 1.),
            );
            cx.simulate_mouse_move(center, None, Modifiers::default());
            assert_eq!(edge_backgrounds(cx), [highlight.opacity(0.55)], "{theme:?}");
            cx.simulate_mouse_move(right_edge, None, Modifiers::default());
            assert_eq!(edge_backgrounds(cx), [highlight], "{theme:?}");

            view.update(cx, |view, cx| view.toggle_reading_focus(cx));
            let actual = backgrounds(cx);
            let amoled = Palette::selected(ThemeSetting::Amoled);
            assert!(actual.contains(&amoled.reader_bg.into()), "{theme:?}");
            assert!(actual.contains(&amoled.elevated.into()), "{theme:?}");
            assert!(actual.iter().all(|bg| bg.as_solid().is_some()), "{theme:?}");
            assert_eq!(
                focus_backgrounds.get_or_insert_with(|| actual.clone()),
                &actual,
                "{theme:?}"
            );

            view.update(cx, |view, cx| view.toggle_reading_focus(cx));
            assert_eq!(edge_backgrounds(cx), [highlight], "{theme:?}");
        }

        view.update(cx, |view, cx| view.toggle_reading_focus(cx));
        assert!(edge_backgrounds(cx).is_empty());
        cx.simulate_click(right_edge, Modifiers::default());
        assert_eq!(cx.update(|_, app| view.read(app).current_page()), 2);
        view.update(cx, |view, cx| view.toggle_reading_focus(cx));
        assert_eq!(cx.update(|_, app| view.read(app).current_page()), 2);
        assert_eq!(edge_backgrounds(cx).len(), 2);

        view.update(cx, |view, cx| {
            view.mode = ReaderMode::Continuous;
            cx.notify();
        });
        assert!(edge_backgrounds(cx).is_empty());

        view.update(cx, |view, cx| view.toggle_reading_focus(cx));
        let amoled = Palette::selected(ThemeSetting::Amoled);
        let focus_backgrounds = backgrounds(cx);
        assert!(focus_backgrounds.contains(&amoled.reader_bg.into()));
        for theme in [ThemeSetting::Light, ThemeSetting::Sakura] {
            cx.update(|_, app| {
                gpui_component::Theme::change(crate::theme_mode(theme), None, app);
                set_palette(Palette::selected(theme), app);
            });
            assert_eq!(backgrounds(cx), focus_backgrounds, "{theme:?}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[gpui::test]
    fn dropping_reader_cancels_queued_disk_loads(cx: &mut TestAppContext) {
        let dir = test_cache_dir("cancel");
        let loader = Arc::new(ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            1024 * 1024,
            Some(dir.clone()),
        ));
        let gallery = mock_gallery(42);
        for page in &gallery.pages {
            loader
                .seed_disk_cache_for_tests(&page.path, &png_bytes(8, 12))
                .unwrap();
        }
        let view = cx.new(|cx| ReaderView::new(gallery, loader.clone(), 1, &page_settings(), cx));
        drop(view);
        cx.update(|_| {});
        cx.run_until_parked();
        assert_eq!(loader.cached_bytes(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui::test]
    fn reader_releases_distant_pages_and_cancels_obsolete_work(cx: &mut TestAppContext) {
        let dir = test_cache_dir("retention");
        let loader = Arc::new(ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            0,
            Some(dir.clone()),
        ));
        let mut gallery = mock_gallery(42);
        let bytes = png_bytes(8, 12);
        gallery.pages = (1..=32)
            .map(|number| {
                let path = format!("galleries/42/{number}.png");
                loader.seed_disk_cache_for_tests(&path, &bytes).unwrap();
                PageInfo {
                    number,
                    path,
                    ..page(8, 12)
                }
            })
            .collect();
        let view = cx.new(|cx| ReaderView::new(gallery, loader.clone(), 1, &page_settings(), cx));
        cx.run_until_parked();
        let first = view.update(cx, |v, cx| {
            let first = Arc::downgrade(&v.pages[&0]);
            for _ in 1..32 {
                v.go_next(cx);
            }
            assert!(v.pages.is_empty());
            assert_eq!(v.loading.len(), 2);
            first
        });
        cx.run_until_parked();
        assert!(first.upgrade().is_none());
        view.update(cx, |v, cx| {
            assert_eq!(v.pages.len(), 2);
            assert!(v.pages.contains_key(&31));
            v.mode = ReaderMode::Continuous;
            v.schedule_preload(5..7, cx);
            v.schedule_preload(0..2, cx);
            assert_eq!(v.loading.len(), 5);
        });
        cx.run_until_parked();
        view.update(cx, |v, cx| {
            assert!(v.errors.is_empty());
            assert_eq!(v.pages.len(), 5);
            assert!((0..5).all(|ix| v.pages.contains_key(&ix)));
            v.schedule_preload(16..18, cx);
        });
        drop(view);
        cx.update(|_| {});
        cx.run_until_parked();
        assert_eq!(Arc::strong_count(&loader), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Ридер в headless-окне (`TestAppContext`): страницы из дискового
    /// кэша загружаются и список рендерится. Поймал бы ошибки пайплайна
    /// отрисовки (list prepaint → `render_page` → `weak.update`) и проверяет
    /// цепочку `spawn_load` до состояния: GPUI-задача → `background_executor`
    /// → `Compat` → `load()` (ветка кэша) → состояние → `notify`.
    #[gpui::test]
    async fn reader_renders_pages_from_disk_cache(cx: &mut TestAppContext) {
        // Как и в `main`: gpui-component требует инициализации (Theme и др.).
        cx.update(gpui_component::init);
        let dir = test_cache_dir("disk");
        let loader = Arc::new(ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            16 * 1024 * 1024,
            Some(dir.clone()),
        ));
        let gallery = mock_gallery(42);
        let expected = gallery.pages.len();
        let bytes = png_bytes(800, 1200);
        for page in &gallery.pages {
            loader
                .seed_disk_cache_for_tests(&page.path, &bytes)
                .expect("seed disk cache");
        }

        let (view, cx) = cx.add_window_view(move |_window, cx| {
            ReaderView::new(gallery.clone(), loader.clone(), 1, &Settings::default(), cx)
        });
        cx.run_until_parked();

        let (pages, errors) = cx.update(|_, app| {
            let view = view.read(app);
            (view.pages.len(), view.errors.len())
        });
        assert_eq!(errors, 0, "ошибки загрузки страниц");
        assert_eq!(pages, expected, "все страницы из кэша");
        let viewport_height =
            cx.update(|_, app| view.read(app).list_state.viewport_bounds().size.height);
        assert!(
            viewport_height > px(100.),
            "ридер должен занимать область под шапкой"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Навигация постраничного режима (этап 8b): «Далее» / «‹ Назад»
    /// меняют текущую страницу, границы клампятся; рендер постраничного
    /// режима (одна страница + панель навигации) не паникует.
    #[gpui::test]
    async fn page_mode_navigation(cx: &mut TestAppContext) {
        // Как и в `main`: gpui-component требует инициализации (Theme и др.).
        cx.update(gpui_component::init);
        let dir = test_cache_dir("page-mode");
        let loader = Arc::new(ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            16 * 1024 * 1024,
            Some(dir.clone()),
        ));
        let gallery = mock_gallery(42);
        let expected = gallery.pages.len();
        let bytes = png_bytes(800, 1200);
        for page in &gallery.pages {
            loader
                .seed_disk_cache_for_tests(&page.path, &bytes)
                .expect("seed disk cache");
        }

        let (view, cx) = cx.add_window_view(move |_window, cx| {
            ReaderView::new(gallery.clone(), loader.clone(), 1, &page_settings(), cx)
        });
        cx.run_until_parked();

        // «Далее»: 1 → 2 (страницы подгружаются из кэша).
        view.update(cx, |v, cx| v.go_next(cx));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, app| view.read(app).current_page), 2);
        // «‹ Назад»: 2 → 1.
        view.update(cx, |v, cx| v.go_prev(cx));
        cx.run_until_parked();
        assert_eq!(cx.update(|_, app| view.read(app).current_page), 1);

        // Границы: «‹ Назад» на первой странице остаётся на ней.
        for _ in 0..3 {
            view.update(cx, |v, cx| v.go_prev(cx));
        }
        assert_eq!(cx.update(|_, app| view.read(app).current_page), 1);
        // Переход за последнюю страницу возвращает к карточке.
        view.update(cx, |v, cx| {
            for _ in 1..expected {
                v.go_next(cx);
            }
            assert!(!v.finished);
            v.go_next(cx);
            assert!(v.finished);
        });
        assert_eq!(cx.update(|_, app| view.read(app).current_page), expected);

        std::fs::remove_dir_all(&dir).ok();
    }

    /// Ридер грузит страницы по «сети» (wiremock на localhost) — регрессионный
    /// тест обёртки [`async_compat::Compat`] в `spawn_load`: у исполнителя
    /// GPUI нет tokio-контекста, без Compat `loader.load()` паникует «no
    /// reactor running» (§7).
    ///
    /// Два приёмов для недетерминированного участка:
    /// - wiremock живёт на отдельном многопоточном Tokio-рантайме (у
    ///   `#[gpui::test]` своего рантайма нет), держим до конца теста;
    /// - `allow_parking()`: TestScheduler иначе считает пробуждения задач из
    ///   потоков реального I/O (fallback-рантайм async-compat) ошибкой
    ///   недетерминированности; этот режим и создан для «настоящего I/O в
    ///   иначе детерминированном тесте» (см. документацию gpui).
    #[gpui::test]
    async fn reader_loads_pages_over_network(cx: &mut TestAppContext) {
        // Как и в `main`: gpui-component требует инициализации (Theme и др.).
        cx.update(gpui_component::init);
        cx.executor().allow_parking();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .build()
            .expect("tokio runtime");
        let server = runtime.block_on(async {
            let server = wiremock::MockServer::start().await;
            wiremock::Mock::given(wiremock::matchers::method("GET"))
                .respond_with(
                    wiremock::ResponseTemplate::new(200).set_body_bytes(png_bytes(800, 1200)),
                )
                .mount(&server)
                .await;
            server
        });

        let loader = Arc::new(ImageLoader::for_tests(
            vec![server.uri()],
            16 * 1024 * 1024,
            None,
        ));
        let gallery = mock_gallery(7);
        let expected = gallery.pages.len();
        let (view, cx) = cx.add_window_view(move |_window, cx| {
            ReaderView::new(gallery.clone(), loader.clone(), 1, &Settings::default(), cx)
        });

        // Сеть настоящая: ждём завершения с таймаутом (на ошибке тест не
        // виснет вечно).
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        let (pages, errors) = loop {
            cx.run_until_parked();
            let state = cx.update(|_, app| {
                let view = view.read(app);
                (view.pages.len(), view.errors.len())
            });
            if state.0 == expected || state.1 > 0 || std::time::Instant::now() > deadline {
                break state;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };

        assert_eq!(errors, 0, "ошибки загрузки страниц");
        assert_eq!(pages, expected, "страницы загружены через Compat");
        // Рантайм и сервер намеренно не дропаем: пул соединений reqwest
        // (fallback-рантайм async-compat) может держать соединения, а
        // порядок дропов способен привести к deadlock.
        std::mem::forget(server);
        std::mem::forget(runtime);
    }
}
