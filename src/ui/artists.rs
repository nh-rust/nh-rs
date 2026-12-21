//! Кликабельные имена авторов на карточках и в деталях.
use super::theme::current_palette;
use crate::api::models::Tag;
use gpui::prelude::*;
use gpui::*;
use gpui_component::{h_flex, tooltip::Tooltip};

/// Каждое имя открывает свой тег. Событие не должно доходить до карточки.
pub(super) fn links<T: 'static>(
    artists: Vec<Tag>,
    details: bool,
    select: fn(&mut T, Tag),
    cx: &mut Context<T>,
) -> Div {
    let palette = current_palette(cx);
    let count = artists.len();
    h_flex()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .gap_x_1()
        .when(details, |row| {
            row.text_sm().child(if count == 1 {
                "Автор:"
            } else {
                "Авторы:"
            })
        })
        .when(!details, |row| row.text_xs())
        .children(artists.into_iter().enumerate().map(|(i, tag)| {
            let label = format!("Работы автора {}", tag.name);
            let keyboard = tag.clone();
            let text = if i + 1 < count {
                format!("{},", tag.name)
            } else {
                tag.name.clone()
            };
            div()
                .id(("artist", tag.id))
                .min_w_0()
                .max_w_full()
                .truncate()
                .role(Role::Button)
                .aria_label(label.clone())
                .tab_index(0)
                .cursor_pointer()
                .text_color(palette.accent)
                .hover(|el| el.text_color(palette.accent_hover).underline())
                .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
                .child(text)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    select(this, tag.clone());
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        cx.stop_propagation();
                        select(this, keyboard.clone());
                        cx.notify();
                    }
                }))
        }))
}
