//! Экран «Теги» (§3 `AGENTS.md`, этап 7a): авторы, группы, теги, паралели,
//! персонажи, категории и языки.
//!
//! Данные берутся из [`MangaApi`](crate::api::MangaApi):
//! - `GET /tags/{type}` — список тегов выбранного типа (серверная пагинация);
//! - клик по тегу фиксирует [`tag_selected`](TagsView::take_tag_selected) —
//!   AppView открывает Library в режиме «галереи с тегом»
//!   (`GET /galleries/tagged`).
//!
//! На вкладках «Авторы» и «Группы» (этап 9b) у каждой строки есть
//! «Следить» / «Не следить»: отметка хранится локально
//! (`data_dir/followed.json`); экран подписок управляет загрузкой снимка.
//!
//! Поиск по началу имени — `POST /tags/search`, до 50 совпадений.
//! Ошибки — [`ApiError::user_message`] + «Повторить»; 401/403 поднимают флаг
//! [`key_rejected`](TagsView::take_key_rejected) (ленивая валидация, §6).

use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use std::{collections::HashSet, rc::Rc};

use super::followed::FollowStatus;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{Sizable, h_flex, v_flex};

use crate::api::models::{Tag, TagType};
use crate::api::{ApiError, ApiHandle};
use crate::settings::{Settings, TagSort};
use crate::store;
use crate::ui::input as input_behavior;
use crate::ui::theme::current_palette;

/// Состояние списка тегов.
enum TagsState {
    /// Запрос в полёте.
    Loading,
    /// Теги загружены.
    Loaded(Vec<Tag>),
    /// Запрос завершился ошибкой.
    Err(ApiError),
}

/// Экран «Теги»: вкладки типов + список «имя · счётчик».
pub struct TagsView {
    api: ApiHandle,
    /// Активная вкладка (тип тегов).
    tag_type: TagType,
    state: TagsState,
    /// Текущая страница (1-based).
    page: u32,
    /// Всего страниц (минимум 1).
    num_pages: u32,
    /// Всего тегов (если известно из конверта).
    total: Option<u64>,
    /// Поколение запроса: ответы на устаревшие запросы отбрасываются.
    generation: u64,
    /// Сервер отклонил ключ (401/403): ленивая валидация (§6).
    key_rejected: bool,
    /// Выбран тег (AppView забирает через `take_tag_selected`).
    tag_selected: Option<Tag>,
    /// Запрошен возврат (AppView забирает через `take_back`).
    back: bool,
    request: Task<()>,
    /// Начало имени в текущем разделе.
    filter: String,
    /// Поле фильтра (создаётся при первом render — нужен `&mut Window`).
    filter_input: Option<Entity<InputState>>,
    /// ID отслеживаемых тегов (этап 9b): обновляется при смене вкладки
    /// «Авторы»/«Группы» и после переключения «Следить».
    followed: HashSet<u64>,
    follow_request: Option<Tag>,
    follow_busy: bool,
    follow_status: Option<Rc<FollowStatus>>,
    sort: TagSort,
}

impl TagsView {
    pub(crate) fn window_title(&self) -> String {
        tr(self.tag_type.label_ru())
    }

    /// Создаёт экран и запускает загрузку первой страницы тегов.
    pub fn new(api: ApiHandle, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            api: api.clone(),
            tag_type: TagType::Tag,
            state: TagsState::Loading,
            page: 1,
            num_pages: 1,
            total: None,
            generation: 0,
            key_rejected: false,
            tag_selected: None,
            back: false,
            request: Task::ready(()),
            filter: String::new(),
            filter_input: None,
            followed: HashSet::new(),
            follow_request: None,
            follow_busy: false,
            follow_status: None,
            sort: Settings::load()
                .tag_sorts
                .get("tag")
                .copied()
                .unwrap_or_default(),
        };
        view.refresh_followed();
        view.fetch(cx);
        view
    }

    /// Обновляет набор ID отслеживаемых тегов из локального хранилища
    /// (этап 9b). Набор нужен только вкладкам «Авторы» и «Группы» — для
    /// остальных типов он пуст (кнопка «Следить» не рисуется).
    fn refresh_followed(&mut self) {
        self.followed = if matches!(self.tag_type, TagType::Artist | TagType::Group) {
            store::load_followed()
                .into_iter()
                .map(|entry| entry.tag_id)
                .collect()
        } else {
            HashSet::new()
        };
    }

    pub(crate) fn take_follow_request(&mut self) -> Option<Tag> {
        self.follow_request.take()
    }
    pub(crate) fn sync_followed(
        &mut self,
        busy: bool,
        status: Option<Rc<FollowStatus>>,
        cx: &mut Context<Self>,
    ) {
        self.refresh_followed();
        self.follow_busy = busy;
        self.follow_status = status;
        cx.notify();
    }

    /// Запускает загрузку текущей страницы выбранного типа.
    ///
    /// Увеличивает поколение: ответы на устаревшие запросы отбрасываются.
    fn fetch(&mut self, cx: &mut Context<Self>) {
        self.run_query(false, cx);
    }

    fn run_query(&mut self, debounce: bool, cx: &mut Context<Self>) {
        self.state = TagsState::Loading;
        self.generation += 1;
        let request_gen = self.generation;
        let api = self.api.clone();
        let tag_type = self.tag_type;
        let page = self.page;
        let query = self.filter.clone();
        self.request = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if debounce {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
            }
            let result = if query.is_empty() {
                api.list_tags(tag_type, page, None).await
            } else {
                api.search_tags(tag_type, &query).await
            };
            match result {
                Ok(page) => {
                    this.update(cx, |view, cx| {
                        if view.generation != request_gen {
                            return;
                        }
                        view.num_pages = page.num_pages.unwrap_or(1).max(1);
                        view.total = page.total;
                        view.state = TagsState::Loaded(page.result);
                        cx.notify();
                    })
                    .ok();
                }
                Err(err) => {
                    this.update(cx, |view, cx| {
                        if view.generation != request_gen {
                            return;
                        }
                        // Ленивая валидация ключа (§6): 401/403 — AppView
                        // удалит ключ и вернёт на Onboarding.
                        if matches!(err, ApiError::Unauthorized(_)) {
                            view.key_rejected = true;
                        }
                        view.state = TagsState::Err(err);
                        cx.notify();
                    })
                    .ok();
                }
            }
        });
    }

    /// Переключает вкладку типа и загружает первую страницу.
    ///
    /// Поисковый запрос сохраняется между вкладками.
    fn select_type(&mut self, tag_type: TagType, cx: &mut Context<Self>) {
        if self.tag_type == tag_type {
            return;
        }
        self.tag_type = tag_type;
        self.sort = Settings::load()
            .tag_sorts
            .get(tag_type.as_str())
            .copied()
            .unwrap_or_default();
        self.page = 1;
        self.num_pages = 1;
        self.state = TagsState::Loading;
        self.refresh_followed();
        cx.notify();
        self.fetch(cx);
    }

    fn set_sort(&mut self, sort: TagSort, cx: &mut Context<Self>) {
        self.sort = sort;
        let mut settings = Settings::load();
        settings
            .tag_sorts
            .insert(self.tag_type.as_str().to_owned(), sort);
        if let Err(error) = settings.save() {
            tracing::warn!(%error, "не удалось сохранить сортировку тегов");
            self.follow_status = Some(Rc::new(FollowStatus::Message(
                "Не удалось сохранить сортировку",
            )));
        }
        cx.notify();
    }

    /// Стрелки переключают страницы сервиса, поиск по имени не имеет пагинации.
    fn change_page(&mut self, next: bool, cx: &mut Context<Self>) {
        if !matches!(self.state, TagsState::Loaded(_)) || !self.filter.is_empty() {
            return;
        }
        self.page = match next {
            true if self.page < self.num_pages => self.page + 1,
            false if self.page > 1 => self.page - 1,
            _ => return,
        };
        self.fetch(cx);
        cx.notify();
    }

    /// «Повторить» после ошибки.
    fn retry(&mut self, cx: &mut Context<Self>) {
        self.state = TagsState::Loading;
        cx.notify();
        self.fetch(cx);
    }

    /// Забирает выбранный тег (AppView: открыть галереи с тегом).
    pub fn take_tag_selected(&mut self) -> Option<Tag> {
        std::mem::take(&mut self.tag_selected)
    }

    /// Запрошен ли возврат (AppView: показать Library).
    pub fn back_requested(&self) -> bool {
        self.back
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    /// Забирает флаг «ключ отклонён сервисом» (AppView).
    pub fn take_key_rejected(&mut self) -> bool {
        std::mem::take(&mut self.key_rejected)
    }

    /// Создаёт поле фильтра при первом render (нужен `&mut Window`).
    fn ensure_filter_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter_input.is_some() {
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, window, cx| {
                let debounce = match event {
                    InputEvent::Change => true,
                    InputEvent::PressEnter { .. } => false,
                    _ => return,
                };
                let query = input.read(cx).value().trim().to_string();
                if debounce && this.filter == query {
                    return;
                }
                this.filter = query;
                this.page = 1;
                this.num_pages = 1;
                this.run_query(debounce, cx);
                cx.notify();
                if matches!(event, InputEvent::PressEnter { .. }) {
                    window.blur(cx);
                }
            },
        )
        .detach();
        self.filter_input = Some(input);
    }
}

impl Render for TagsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_filter_input(window, cx);
        if let Some(input) = &self.filter_input {
            input_behavior::localize_placeholder(
                input,
                "Начало имени · до 50 совпадений",
                window,
                cx,
            );
        }
        let palette = current_palette(cx);
        let width = super::shelf::content_width(window, cx);
        let padding = super::scale::scaled_px(16., cx);
        let gap = super::scale::scaled_px(4., cx);
        let (tag_columns, _) = super::shelf::grid_geometry(
            width - padding * 2.,
            gap,
            super::scale::scaled_px(168., cx),
            5,
        );

        // Шапка: «Назад», заголовок, счётчик.
        let mut header = super::components::screen_header()
            .flex_wrap()
            .child(super::components::section_heading(
                super::components::back_button("tags-back").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    },
                )),
                tr("Теги"),
            ))
            .child(div().flex_1().min_w_0());
        if let TagsState::Loaded(tags) = &self.state {
            header = header.child(div().text_sm().child(tr_format!(
                "Показано {}{}",
                "Showing {}{}",
                tags.len(),
                match self.total {
                    Some(total) => tr_format!(" из {total}", " of {total}"),
                    None => String::new(),
                }
            )));
        }
        let screen = v_flex().size_full().child(header);
        let mut view = v_flex()
            .flex_1()
            .min_h_0()
            .px(padding)
            .pb(padding)
            .pt_3()
            .gap_3();

        // Вкладки типов.
        let tabs = TagType::ALL
            .iter()
            .map(|tag_type| {
                let active = *tag_type == self.tag_type;
                div()
                    .cursor_pointer()
                    .id(format!("tag-tab-{}", tag_type.as_str()))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .when(active, |el| {
                        el.bg(palette.accent_muted)
                            .text_color(palette.text)
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!active, |el| {
                        el.bg(palette.surface)
                            .text_color(palette.text)
                            .hover(|e| e.bg(palette.elevated))
                    })
                    .child(div().text_sm().child(tr_static(tag_type.label_ru())))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_type(*tag_type, cx);
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        view = view.child(h_flex().gap_1().flex_wrap().children(tabs));

        // Поиск по всему справочнику выбранного типа.
        if let Some(input) = &self.filter_input {
            view = view.child(div().w(rems(20.)).max_w_full().child(
                input_behavior::blur_on_outside(
                    input.clone(),
                    Input::new(input).cleanable(true),
                    cx,
                ),
            ));
        }

        view = view.child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    Button::new("tags-sort-alpha")
                        .label(tr("По алфавиту"))
                        .when(self.sort == TagSort::Alphabetical, |b| b.primary())
                        .on_click(
                            cx.listener(|this, _, _, cx| this.set_sort(TagSort::Alphabetical, cx)),
                        ),
                )
                .child(
                    Button::new("tags-sort-popularity")
                        .label(tr("По популярности"))
                        .when(self.sort == TagSort::Popularity, |b| b.primary())
                        .on_click(
                            cx.listener(|this, _, _, cx| this.set_sort(TagSort::Popularity, cx)),
                        ),
                ),
        );

        if let Some(status) = &self.follow_status
            && matches!(self.tag_type, TagType::Artist | TagType::Group)
        {
            view = view.child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(status.text()),
            );
        }
        // Список тегов.
        match &self.state {
            TagsState::Loading => {
                view = view.child(div().text_sm().child(tr("Загрузка…")));
            }
            TagsState::Err(err) => {
                let message = err.user_message();
                view = view
                    .child(div().text_sm().text_color(palette.error).child(message))
                    .child(
                        Button::new("tags-retry")
                            .label(tr("Повторить"))
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    );
            }
            TagsState::Loaded(tags) => {
                if tags.is_empty() {
                    view = view.child(
                        div()
                            .text_sm()
                            .child(tr("Совпадений нет. Проверьте начало имени и вкладку.")),
                    );
                }
                // Отслеживание доступно только для авторов и групп (этап 9b).
                let followable = matches!(self.tag_type, TagType::Artist | TagType::Group);
                let mut sorted = tags.clone();
                match self.sort {
                    TagSort::Alphabetical => {
                        sorted.sort_by_cached_key(|tag| tag.name.to_lowercase())
                    }
                    TagSort::Popularity => sorted.sort_by(|a, b| {
                        b.count
                            .cmp(&a.count)
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                    }),
                }
                let rows = sorted
                    .into_iter()
                    .map(|tag| {
                        h_flex()
                            .cursor_pointer()
                            .id(("tag-row", tag.id))
                            .debug_selector(|| format!("tag-cell-{}", tag.id))
                            .w_full()
                            .min_w_0()
                            .px_2()
                            .py_1()
                            .gap_1()
                            .rounded_sm()
                            .hover(|el| el.bg(palette.elevated))
                            .child(
                                div()
                                    .debug_selector(|| format!("tag-name-{}", tag.id))
                                    .text_sm()
                                    .min_w_0()
                                    .flex_1()
                                    .truncate()
                                    .child(tag.name.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .flex_shrink_0()
                                    .when(followable, |el| el.max_w(relative(0.25)).truncate())
                                    .text_color(palette.text_secondary)
                                    .child(format!("· {}", tag.count)),
                            )
                            .when(followable, |row| {
                                let tag_for_button = tag.clone();
                                row.child(
                                    Button::new(("tag-follow", tag.id))
                                        .flex_shrink_0()
                                        .debug_selector(|| format!("tag-follow-{}", tag.id))
                                        .small()
                                        .disabled(self.follow_busy)
                                        .label(tr_static(if self.followed.contains(&tag.id) {
                                            "Не следить"
                                        } else {
                                            "Следить"
                                        }))
                                        .ghost()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.follow_request = Some(tag_for_button.clone());
                                            cx.notify();
                                        })),
                                )
                            })
                            .tooltip({
                                let name = tag.name.clone();
                                move |window, cx| {
                                    gpui_component::tooltip::Tooltip::new(name.clone())
                                        .build(window, cx)
                                }
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.tag_selected = Some(tag.clone());
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect::<Vec<_>>();
                view = view.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .id(format!("tag-grid-scroll-{}", self.generation))
                        .child(
                            div()
                                .w_full()
                                .debug_selector(|| "tag-grid".into())
                                .grid()
                                .grid_cols(tag_columns as u16)
                                .items_start()
                                .gap(gap)
                                .children(rows),
                        ),
                );
            }
        }

        if !self.filter.is_empty() {
            return screen.child(view);
        }
        let loaded = matches!(self.state, TagsState::Loaded(_));
        let can_prev = loaded && self.page > 1;
        let can_next = loaded && self.page < self.num_pages;
        view = view.child(
            h_flex()
                .gap_2()
                .items_center()
                .flex_wrap()
                .child(
                    Button::new("tags-prev-page")
                        .label(tr("‹"))
                        .disabled(!can_prev)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.change_page(false, cx);
                        })),
                )
                .child(div().text_sm().child(tr_format!(
                    "Стр. {} / {}",
                    "Page {} / {}",
                    self.page,
                    self.num_pages
                )))
                .child(
                    Button::new("tags-next-page")
                        .label(tr("›"))
                        .disabled(!can_next)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.change_page(true, cx);
                        })),
                ),
        );

        screen.child(view)
    }
}

#[cfg(test)]
mod tests {
    // Точечный импорт: `use super::*` тянет макросы GPUI и упирается в
    // recursion limit при развёртке `#[test]`.
    use super::TagsView;
    use crate::api::mock::MockMangaApi;
    use crate::api::models::TagType;
    use gpui::AppContext;
    use std::sync::Arc;

    /// Проверяем реальные границы ячеек: промежутки не должны вытеснять
    /// пятую колонку, а короткая таблица не растягивается по высоте.
    #[cfg(debug_assertions)]
    #[gpui::test]
    async fn tag_grid_fills_width_and_reflows(cx: &mut gpui::TestAppContext) {
        use crate::settings::UiScale;
        use gpui::{AppContext, ParentElement, Render, Styled, div, px, size};
        use gpui_component::Root;

        struct Content(gpui::Entity<TagsView>);
        impl Render for Content {
            fn render(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) -> impl gpui::IntoElement {
                div().size_full().child(
                    div()
                        .h_full()
                        .w(crate::ui::shelf::content_width(window, cx))
                        .child(self.0.clone()),
                )
            }
        }
        cx.update(gpui_component::init);
        let tags = cx.new(|cx| TagsView::new(Arc::new(MockMangaApi::new()), cx));
        let content = tags.clone();
        let (_, cx) = cx.add_window_view(move |window, cx| {
            let view = cx.new(|_| Content(content));
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        cx.update(|_, app| {
            tags.update(app, |tags, cx| {
                tags.sort = crate::settings::TagSort::Alphabetical;
                tags.state = super::TagsState::Loaded(
                    (1..=8)
                        .map(|id| crate::api::models::Tag {
                            id,
                            tag_type: "language".into(),
                            name: format!("Language {id}"),
                            slug: String::new(),
                            url: String::new(),
                            count: id,
                            description: None,
                        })
                        .collect(),
                );
                cx.notify();
            });
        });
        for (width, compact, scale, columns, last, next) in [
            (
                1440.,
                false,
                UiScale::Percent100,
                5,
                "tag-cell-5",
                "tag-cell-6",
            ),
            (
                1080.,
                false,
                UiScale::Percent100,
                4,
                "tag-cell-4",
                "tag-cell-5",
            ),
            (
                1080.,
                true,
                UiScale::Percent100,
                5,
                "tag-cell-5",
                "tag-cell-6",
            ),
            (
                760.,
                true,
                UiScale::Percent100,
                3,
                "tag-cell-3",
                "tag-cell-4",
            ),
            (
                560.,
                true,
                UiScale::Percent100,
                2,
                "tag-cell-2",
                "tag-cell-3",
            ),
            (
                1440.,
                true,
                UiScale::Percent150,
                5,
                "tag-cell-5",
                "tag-cell-6",
            ),
            (
                560.,
                true,
                UiScale::Percent150,
                1,
                "tag-cell-1",
                "tag-cell-2",
            ),
        ] {
            cx.simulate_resize(size(px(width), px(800.)));
            cx.update(|window, app| {
                crate::ui::shelf::set_sidebar_compact(compact, app);
                crate::ui::scale::apply(scale, app);
                let _ = window.draw(app);
            });
            let grid = cx.debug_bounds("tag-grid").unwrap();
            let first = cx.debug_bounds("tag-cell-1").unwrap();
            let last = cx.debug_bounds(last).unwrap();
            let next = cx.debug_bounds(next).unwrap();
            assert_eq!(
                first.origin.y, last.origin.y,
                "{columns} columns at {width}"
            );
            assert!(
                (last.origin.x + last.size.width - grid.origin.x - grid.size.width).abs() <= px(1.)
            );
            assert!(next.origin.y > first.origin.y && next.origin.y - first.origin.y < px(64.));
            assert_eq!(next.origin.x, first.origin.x);
        }
        cx.update(|window, app| {
            tags.update(app, |tags, cx| {
                let super::TagsState::Loaded(items) = &mut tags.state else {
                    panic!("теги не загружены");
                };
                let template = items[0].clone();
                items.extend((9..=120).map(|id| crate::api::models::Tag {
                    id,
                    name: format!("Language {id:03}"),
                    ..template.clone()
                }));
                tags.sort = crate::settings::TagSort::Popularity;
                cx.notify();
            });
            let _ = window.draw(app);
        });
        let first = cx.debug_bounds("tag-cell-8").unwrap();
        let last = cx.debug_bounds("tag-cell-120").unwrap();
        assert!(last.origin.y > first.origin.y + px(800.));
        for tag_type in [TagType::Artist, TagType::Group] {
            cx.simulate_resize(size(px(1430.), px(800.)));
            cx.update(|window, app| {
                tags.update(app, |tags, cx| {
                    tags.tag_type = tag_type;
                    tags.followed.insert(1);
                    if let super::TagsState::Loaded(items) = &mut tags.state {
                        items[0].name = "A very long name that cannot fit in the tag cell".into();
                        items[0].count = 999_999;
                    }
                    cx.notify();
                });
                let _ = window.draw(app);
            });
            for (cell, name, button) in [
                ("tag-cell-1", "tag-name-1", "tag-follow-1"),
                ("tag-cell-2", "tag-name-2", "tag-follow-2"),
            ] {
                let cell = cx.debug_bounds(cell).unwrap();
                let name = cx.debug_bounds(name).unwrap();
                let button = cx.debug_bounds(button).unwrap();
                assert!((name.center().y - button.center().y).abs() <= px(1.));
                assert!(name.size.width > px(0.), "{cell:?} {name:?} {button:?}");
                assert!(name.right() <= button.left() && button.right() <= cell.right());
            }
        }
    }

    #[gpui::test]
    async fn tag_arrows_switch_server_pages_directly(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let view = cx.new(|cx| TagsView::new(Arc::new(MockMangaApi::new()), cx));
        view.update(cx, |view, cx| {
            view.num_pages = 41;
            view.page = 4;
            for (next, page) in [(true, 5), (false, 4)] {
                view.state = super::TagsState::Loaded(crate::api::mock::mock_tags(TagType::Tag));
                let generation = view.generation;
                view.change_page(next, cx);
                assert_eq!(view.page, page);
                assert_eq!(view.generation, generation + 1);
            }
        });
    }

    /// Экран создаётся с дефолтной вкладкой «Теги» и загрузкой.
    #[gpui::test]
    async fn tags_view_starts_on_default_tab(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let view = cx.new(|cx| TagsView::new(Arc::new(MockMangaApi::new()), cx));
        view.update(cx, |view, _| {
            assert_eq!(view.tag_type, TagType::Tag);
            assert_eq!(view.page, 1);
            assert!(view.filter.is_empty());
        });
    }

    /// `take_tag_selected` / `take_back` / `take_key_rejected` забирают
    /// флаги один раз (паттерн take-флагов, §6.2).
    #[gpui::test]
    async fn tags_view_flags_are_taken_once(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let view = cx.new(|cx| TagsView::new(Arc::new(MockMangaApi::new()), cx));
        view.update(cx, |view, cx| {
            assert!(view.take_tag_selected().is_none());
            assert!(!view.take_back());
            assert!(!view.take_key_rejected());
            // Флаги выставляются экраном; проверяем механику take.
            view.tag_selected = Some(crate::api::models::Tag {
                id: 1,
                tag_type: "tag".into(),
                name: "fixture".into(),
                slug: "fixture".into(),
                url: String::new(),
                count: 1,
                description: None,
            });
            view.back = true;
            view.key_rejected = true;
            cx.notify();
        });
        view.update(cx, |view, _| {
            let tag = view.take_tag_selected().expect("тег должен забираться");
            assert_eq!(tag.id, 1);
            assert!(view.take_tag_selected().is_none());
            assert!(view.take_back());
            assert!(!view.take_back());
            assert!(view.take_key_rejected());
            assert!(!view.take_key_rejected());
        });
    }
}
