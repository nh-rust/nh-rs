//! Общие элементы интерфейса.

use gpui::{
    Div, ElementId, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, rems,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{button::Button, h_flex};

/// Общая позиция первого ряда над содержимым экрана.
pub(crate) fn screen_header() -> Div {
    h_flex().px_4().pt_4().gap_2().flex_shrink_0()
}

/// Кнопка сохраняет размер и положение даже при переносе соседних действий.
pub(crate) fn back_button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .label(super::i18n::tr("← Назад"))
        .flex_shrink_0()
        .self_start()
}

/// Заголовок остаётся рядом с «Назад», пока действия шапки переносятся.
pub(crate) fn section_heading(back: Button, title: impl Into<SharedString>) -> Div {
    h_flex()
        .self_start()
        .min_w_0()
        .max_w_full()
        .gap_2()
        .child(back)
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_2xl()
                // Высота строки совпадает с высотой стандартной кнопки (h_8).
                .line_height(rems(2.))
                .font_weight(FontWeight::BOLD)
                .child(title.into()),
        )
}

/// Однострочное название работы с полным текстом в подсказке.
pub(super) fn gallery_title(title: impl Into<SharedString>) -> Stateful<Div> {
    let title = title.into();
    div()
        .id("gallery-title")
        .min_w_0()
        .truncate()
        .child(title.clone())
        .tooltip(move |window, cx| {
            Tooltip::new(title.clone())
                .max_w(rems(26.))
                .whitespace_normal()
                .build(window, cx)
        })
}
