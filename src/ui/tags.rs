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
//! ([`crate::store::toggle_followed`], `data_dir/followed.json`) и
//! показывает экран «Подписки» — ручной просмотр галерей по тегу (push о
//! новых работах в API нет).
//!
//! Вкладки типов — [`TagType::ALL`]; внутри страницы — фильтр по подстроке
//! (клиентский, по загруженной странице) и пагинация «‹» / «›».
//! Ошибки — [`ApiError::user_message`] + «Повторить»; 401/403 поднимают флаг
//! [`key_rejected`](TagsView::take_key_rejected) (ленивая валидация, §6).

use std::collections::HashSet;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};

use crate::api::models::{Tag, TagType};
use crate::api::{ApiError, ApiHandle};
use crate::store;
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
    /// Фильтр по подстроке (клиентский, по загруженной странице).
    filter: String,
    /// Поле фильтра (создаётся при первом render — нужен `&mut Window`).
    filter_input: Option<Entity<InputState>>,
    /// ID отслеживаемых тегов (этап 9b): обновляется при смене вкладки
    /// «Авторы»/«Группы» и после переключения «Следить».
    followed: HashSet<u64>,
}

impl TagsView {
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
            filter: String::new(),
            filter_input: None,
            followed: HashSet::new(),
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

    /// Переключает отслеживание тега «Следить» / «Не следить» (этап 9b).
    ///
    /// Отметка хранится локально ([`store::toggle_followed`]); ошибка
    /// хранилища логируется и не ломает список (как закладки в Details).
    fn toggle_follow(&mut self, tag: &Tag, cx: &mut Context<Self>) {
        match store::toggle_followed(tag.id, tag.tag_type.as_str(), &tag.name) {
            Ok(followed) => {
                if followed {
                    self.followed.insert(tag.id);
                } else {
                    self.followed.remove(&tag.id);
                }
            }
            Err(err) => {
                tracing::warn!(%err, "не удалось переключить отслеживание тега");
            }
        }
        cx.notify();
    }

    /// Запускает загрузку текущей страницы выбранного типа.
    ///
    /// Увеличивает поколение: ответы на устаревшие запросы отбрасываются.
    fn fetch(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let request_gen = self.generation;
        let api = self.api.clone();
        let tag_type = self.tag_type;
        let page = self.page;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let result = api.list_tags(tag_type, page, None).await;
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
        })
        .detach();
    }

    /// Переключает вкладку типа и загружает первую страницу.
    ///
    /// Фильтр по имени сохраняется между вкладками: это инструмент
    /// просмотра списка, а не часть запроса к API.
    fn select_type(&mut self, tag_type: TagType, cx: &mut Context<Self>) {
        if self.tag_type == tag_type {
            return;
        }
        self.tag_type = tag_type;
        self.page = 1;
        self.state = TagsState::Loading;
        self.refresh_followed();
        cx.notify();
        self.fetch(cx);
    }

    /// Переключает страницу списка.
    fn change_page(&mut self, next: bool, cx: &mut Context<Self>) {
        if next {
            if self.page >= self.num_pages {
                return;
            }
            self.page += 1;
        } else if self.page > 1 {
            self.page -= 1;
        } else {
            return;
        }
        self.state = TagsState::Loading;
        cx.notify();
        self.fetch(cx);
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
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Фильтр по имени"));
        // Живой фильтр: каждое изменение обновляет строку фильтра.
        // Клон сущности — замыкание подписки забирает его по значению.
        let input_entity = input.clone();
        cx.subscribe(&input, {
            move |this: &mut Self, _, event: &InputEvent, cx: &mut Context<Self>| {
                if let InputEvent::Change = event {
                    this.filter = input_entity.read(cx).value().to_string();
                    cx.notify();
                }
            }
        })
        .detach();
        self.filter_input = Some(input);
    }
}

impl Render for TagsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_filter_input(window, cx);
        let palette = current_palette(cx);

        let mut view = v_flex().size_full().p_4().gap_3();

        // Шапка: «Назад», заголовок, счётчик.
        let mut header = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("tags-back")
                    .label("‹ Назад")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    })),
            )
            .child(div().text_lg().child("Теги"))
            .child(div().flex_1());
        if let TagsState::Loaded(tags) = &self.state {
            header = header.child(div().text_sm().child(format!(
                "Показано {}{}",
                tags.len(),
                match self.total {
                    Some(total) => format!(" из {total}"),
                    None => String::new(),
                }
            )));
        }
        view = view.child(header);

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
                        el.bg(palette.accent_muted).text_color(palette.accent)
                    })
                    .when(!active, |el| el.text_color(palette.text_secondary))
                    .child(div().text_sm().child(tag_type.label_ru()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_type(*tag_type, cx);
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();
        view = view.child(h_flex().gap_1().flex_wrap().children(tabs));

        // Фильтр по подстроке (клиентский).
        if let Some(input) = &self.filter_input {
            view = view.child(div().w(px(320.)).child(Input::new(input)));
        }

        // Список тегов.
        match &self.state {
            TagsState::Loading => {
                view = view.child(div().text_sm().child("Загрузка…"));
            }
            TagsState::Err(err) => {
                let message = err.user_message();
                view = view
                    .child(div().text_sm().text_color(palette.error).child(message))
                    .child(
                        Button::new("tags-retry")
                            .label("Повторить")
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    );
            }
            TagsState::Loaded(tags) => {
                let filter = self.filter.trim().to_lowercase();
                // Отслеживание доступно только для авторов и групп (этап 9b).
                let followable = matches!(self.tag_type, TagType::Artist | TagType::Group);
                let rows = tags
                    .iter()
                    .filter(|tag| filter.is_empty() || tag.name.to_lowercase().contains(&filter))
                    .map(|tag| {
                        let tag = tag.clone();
                        let followed = followable && self.followed.contains(&tag.id);
                        let count_el = div()
                            .text_sm()
                            .text_color(palette.text_secondary)
                            .child(format!("· {}", tag.count));
                        let right = if followable {
                            let tag_for_button = tag.clone();
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(count_el)
                                .child(
                                    Button::new(("tag-follow", tag.id))
                                        .label(if followed {
                                            "Не следить"
                                        } else {
                                            "Следить"
                                        })
                                        .ghost()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_follow(&tag_for_button, cx);
                                        })),
                                )
                                .into_any_element()
                        } else {
                            count_el.into_any_element()
                        };
                        div()
                            .cursor_pointer()
                            .id(("tag-row", tag.id))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .hover(|el| el.bg(palette.elevated))
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(div().text_sm().child(tag.name.clone()))
                                    .child(right),
                            )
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
                        .overflow_y_scrollbar()
                        .flex()
                        .flex_col()
                        .gap_0()
                        .children(rows),
                );
            }
        }

        // Пагинация.
        let (can_prev, can_next, loading) = match &self.state {
            TagsState::Loading => (false, false, true),
            TagsState::Err(_) => (false, false, false),
            TagsState::Loaded(_) => (self.page > 1, self.page < self.num_pages, false),
        };
        view = view.child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Button::new("tags-prev-page")
                        .label("‹")
                        .disabled(loading || !can_prev)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.change_page(false, cx);
                        })),
                )
                .child(
                    div()
                        .text_sm()
                        .child(format!("Стр. {} / {}", self.page, self.num_pages)),
                )
                .child(
                    Button::new("tags-next-page")
                        .label("›")
                        .disabled(loading || !can_next)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.change_page(true, cx);
                        })),
                ),
        );

        view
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
