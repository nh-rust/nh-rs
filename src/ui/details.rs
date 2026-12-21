//! Экран Details (§3 `AGENTS.md`, этап 4): страница тайтла.
//!
//! Загружает детали галереи из [`MangaApi`](crate::api::MangaApi)
//! (`GET /galleries/{id}`):
//! название, media_id, число страниц, теги и список страниц
//! ([`PageInfo`](crate::api::models::PageInfo): номер и размеры).
//! Состояния — загрузка / успешно / ошибка; при ошибке показывается
//! [`ApiError::user_message`] и кнопка «Повторить». Данные — `MockMangaApi`
//! или реальный клиент; контента реального сервиса нет (README, раздел 16
//! `AGENTS.md`).
//!
//! Кнопка «Назад» фиксирует [`DetailsView::back`]; AppView наблюдает за
//! сущностью и навигирует в Library (паттерн §6.2: выбор → notify → take).
//!
//! Этап 8a: переключатель закладки («☆ В избранное» / «★ В избранном»,
//! локальное хранилище [`crate::store`]) и «Продолжить со стр. N» — если в
//! истории чтения есть запись, ридер открывается с этой страницы.

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::{h_flex, v_flex};

use crate::api::models::{Gallery, Tag};
use crate::api::{ApiError, ApiHandle};
use crate::store;
use crate::ui::theme::current_palette;

/// Состояние экрана деталей.
enum DetailsState {
    /// Запрос в полёте.
    Loading,
    /// Детали загружены.
    Loaded(Box<Gallery>),
    /// Запрос завершился ошибкой.
    Err(ApiError),
}

/// Экран Details: карточка галереи.
pub struct DetailsView {
    api: ApiHandle,
    /// ID загружаемой галереи.
    id: u64,
    state: DetailsState,
    /// Запрошен возврат в Library (AppView забирает через `take_back`).
    back: bool,
    /// Запрошено открытие ридера (AppView забирает через `take_read`).
    read: bool,
    /// Выбран тег (этап 7a): AppView забирает через `take_tag_clicked`
    /// и открывает галереи с тегом (`GET /galleries/tagged`).
    tag_clicked: Option<Tag>,
    /// Сервер отклонил ключ (401/403): ленивая валидация (§6, этап 6).
    /// AppView забирает флаг через [`take_key_rejected`](Self::take_key_rejected)
    /// и возвращает пользователя на Onboarding.
    key_rejected: bool,
    /// Галерея в избранном (этап 8a): состояние локального хранилища
    /// (`store.rs`), читается при создании экрана.
    bookmarked: bool,
    /// Запрошено открытие ридера с заданной страницы (этап 8a: «Продолжить
    /// со стр. N» из истории чтения). AppView забирает через `take_read_from`.
    read_from: Option<usize>,
}

impl DetailsView {
    /// Создаёт экран и запускает загрузку деталей галереи с указанным ID.
    pub fn new(api: ApiHandle, id: u64, cx: &mut Context<Self>) -> Self {
        let view = Self {
            api: api.clone(),
            id,
            state: DetailsState::Loading,
            back: false,
            read: false,
            tag_clicked: None,
            key_rejected: false,
            bookmarked: store::is_bookmarked(id),
            read_from: None,
        };
        view.fetch(cx);
        view
    }

    /// Запускает (или перезапускает) загрузку деталей.
    fn fetch(&self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let id = self.id;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            match api.gallery(id).await {
                Ok(gallery) => {
                    this.update(cx, |view, cx| {
                        view.state = DetailsState::Loaded(Box::new(gallery));
                        cx.notify();
                    })
                    .ok();
                }
                Err(err) => {
                    this.update(cx, |view, cx| {
                        // Ленивая валидация ключа (§6, этап 6): 401/403 —
                        // AppView удалит ключ и вернёт на Onboarding.
                        if matches!(err, ApiError::Unauthorized(_)) {
                            view.key_rejected = true;
                        }
                        view.state = DetailsState::Err(err);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// «Повторить» после ошибки.
    fn retry(&mut self, cx: &mut Context<Self>) {
        self.state = DetailsState::Loading;
        cx.notify();
        self.fetch(cx);
    }

    /// Запрошен ли возврат (AppView: показать Library).
    pub fn back_requested(&self) -> bool {
        self.back
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    /// Запрошено ли открытие ридера (AppView: показать Reader, этап 5).
    pub fn read_requested(&self) -> bool {
        self.read
    }

    /// Забирает запрос открытия ридера.
    pub fn take_read(&mut self) -> bool {
        std::mem::take(&mut self.read)
    }

    /// Забирает выбранный тег (AppView: открыть галереи с тегом, этап 7a).
    pub fn take_tag_clicked(&mut self) -> Option<Tag> {
        std::mem::take(&mut self.tag_clicked)
    }

    /// Забирает флаг «ключ отклонён сервисом» (AppView).
    pub fn take_key_rejected(&mut self) -> bool {
        std::mem::take(&mut self.key_rejected)
    }

    /// Забирает запрос открытия ридера с заданной страницы (AppView,
    /// этап 8a: «Продолжить со стр. N»).
    pub fn take_read_from(&mut self) -> Option<usize> {
        std::mem::take(&mut self.read_from)
    }

    /// Переключает закладку (этап 8a): запись в локальное хранилище
    /// (`store.rs`) и обновление состояния кнопки.
    fn toggle_bookmark(&mut self, title: String, num_pages: u32, cx: &mut Context<Self>) {
        match store::toggle_bookmark(self.id, &title, num_pages) {
            Ok(bookmarked) => self.bookmarked = bookmarked,
            Err(err) => {
                tracing::warn!(%err, "не удалось переключить закладку");
            }
        }
        cx.notify();
    }

    /// Загруженная галерея для ридера (None, если ещё не загружена или
    /// ошибка — кнопка «Читать» в этом случае не показывается).
    pub fn loaded_gallery(&self) -> Option<Gallery> {
        match &self.state {
            DetailsState::Loaded(gallery) => Some((**gallery).clone()),
            DetailsState::Loading | DetailsState::Err(_) => None,
        }
    }
}

impl Render for DetailsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let mut view = v_flex().size_full().p_4().gap_3();

        match &self.state {
            DetailsState::Loading => {
                view = view.child(div().text_sm().child("Загрузка…"));
            }
            DetailsState::Err(err) => {
                let message = err.user_message();
                view = view
                    .child(div().text_sm().text_color(palette.error).child(message))
                    .child(
                        Button::new("details-retry")
                            .label("Повторить")
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    );
            }
            DetailsState::Loaded(gallery) => {
                view = view
                    .child(div().text_lg().child(gallery.display_title().to_string()))
                    .child(div().text_sm().child(format!(
                        "ID {} · media_id {} · {} страниц",
                        gallery.id, gallery.media_id, gallery.num_pages
                    )));

                // Панель действий (этап 8a): «Читать», закладка, «Продолжить
                // со стр. N» (если в истории чтения есть запись). Данные для
                // кликов клонируются заранее — слушатели не заимствуют `self`.
                let has_pages = !gallery.pages.is_empty();
                let bookmark_title = gallery.display_title().to_string();
                let bookmark_pages = gallery.num_pages.max(gallery.pages.len() as u32);
                let bookmarked = self.bookmarked;
                let continue_page = store::last_page_for(self.id);
                let actions = h_flex().gap_2().items_center();
                let actions = if has_pages {
                    actions.child(Button::new("details-read").label("Читать").on_click(
                        cx.listener(|this, _, _, cx| {
                            // «Читать» — всегда с первой страницы: сбрасываем
                            // возможный остаток «Продолжить со стр. N».
                            this.read_from = None;
                            this.read = true;
                            cx.notify();
                        }),
                    ))
                } else {
                    actions
                };
                let actions = actions.child(
                    Button::new("details-bookmark")
                        .label(if bookmarked {
                            "★ В избранном"
                        } else {
                            "☆ В избранное"
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_bookmark(bookmark_title.clone(), bookmark_pages, cx);
                        })),
                );
                let actions = if let (true, Some(page)) = (has_pages, continue_page) {
                    if page > 1 {
                        actions.child(
                            Button::new("details-continue")
                                .label(format!("Продолжить со стр. {page}"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.read_from = Some(page);
                                    this.read = true;
                                    cx.notify();
                                })),
                        )
                    } else {
                        actions
                    }
                } else {
                    actions
                };
                view = view.child(actions);

                if !gallery.tags.is_empty() {
                    // Теги кликабельны (этап 7a): выбор тега открывает
                    // галереи с этим тегом (`GET /galleries/tagged`).
                    let tags = gallery
                        .tags
                        .iter()
                        .map(|tag| {
                            let tag = tag.clone();
                            div()
                                .cursor_pointer()
                                .id(("details-tag", tag.id))
                                .text_sm()
                                .text_color(palette.accent)
                                .child(format!("{} · {}", tag.tag_type, tag.name))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.tag_clicked = Some(tag.clone());
                                    cx.notify();
                                }))
                                .into_any_element()
                        })
                        .collect::<Vec<_>>();
                    view = view.child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().child("Теги:"))
                            .children(tags),
                    );
                }

                if gallery.pages.is_empty() {
                    view = view.child(div().text_sm().child("Страниц нет"));
                } else {
                    let pages = gallery
                        .pages
                        .iter()
                        .map(|page| {
                            div()
                                .p_2()
                                .rounded(px(6.))
                                .child(div().text_sm().child(format!(
                                    "Стр. {}: {}×{}",
                                    page.number, page.width, page.height
                                )))
                        })
                        .collect::<Vec<_>>();
                    view = view.child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().child("Страницы:"))
                            .children(pages),
                    );
                }
            }
        }

        view.child(
            Button::new("details-back")
                .label("Назад")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.back = true;
                    cx.notify();
                })),
        )
    }
}
