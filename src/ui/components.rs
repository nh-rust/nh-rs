//! Общие элементы интерфейса.

use gpui::{
    Div, InteractiveElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement,
    Styled, div, rems,
};
use gpui_component::tooltip::Tooltip;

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
