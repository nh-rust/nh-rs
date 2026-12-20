//! Экран Details (§3 `AGENTS.md`, этап 3): страница тайтла.
//!
//! Показывает выбранную галерею: название, media_id, число страниц и список
//! страниц (`t` — формат, `w`×`h` — размеры). Данные — `MockMangaApi`
//! (`mock_galleries`), реального контента нет (раздел 16 `AGENTS.md`).
//!
//! Кнопка «Назад» фиксирует [`DetailsView::back`]; AppView наблюдает за
//! сущностью и навигирует в Library (паттерн §6.2: выбор → notify → take).

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::v_flex;

use crate::api::models::Gallery;

/// Экран Details: карточка галереи.
pub struct DetailsView {
    gallery: Gallery,
    /// Запрошен возврат в Library (AppView забирает через `take_back`).
    back: bool,
}

impl DetailsView {
    /// Создаёт экран для галереи.
    pub fn new(gallery: Gallery) -> Self {
        Self {
            gallery,
            back: false,
        }
    }

    /// Запрошен ли возврат (AppView: показать Library).
    pub fn back_requested(&self) -> bool {
        self.back
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    /// Галерея, которую показывает экран.
    pub fn gallery(&self) -> &Gallery {
        &self.gallery
    }
}

impl Render for DetailsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gallery = &self.gallery;
        let mut view = v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .child(div().text_lg().child(gallery.title.clone()))
            .child(div().text_sm().child(format!(
                "ID {} · media_id {} · {} страниц",
                gallery.id, gallery.media_id, gallery.num_pages
            )));

        if gallery.pages.is_empty() {
            view = view.child(div().text_sm().child("Страниц нет"));
        } else {
            let pages = gallery
                .pages
                .iter()
                .enumerate()
                .map(|(i, page)| {
                    div()
                        .p_2()
                        .rounded(px(6.))
                        .child(div().text_sm().child(format!(
                            "Стр. {}: {} · {}×{}",
                            i + 1,
                            page.t,
                            page.w,
                            page.h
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
