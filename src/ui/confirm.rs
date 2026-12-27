//! Подтверждения операций с хранилищем в выбранной теме приложения.
use crate::ui::i18n::{tr, tr_static};
use crate::ui::scale::scaled_px;

use gpui::prelude::*;
use gpui::{App, Window, div, px, rems};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{WindowExt as _, h_flex};

use super::theme::current_palette;

/// Заголовок и кнопки остаются на месте, длинный текст прокручивается в теле диалога.
pub(crate) fn confirm_storage(
    window: &mut Window,
    cx: &mut App,
    title: &'static str,
    detail: String,
    action: &'static str,
    confirm: impl Fn(&mut App) + Clone + 'static,
) {
    window.open_dialog(cx, move |dialog, window, cx| {
        let palette = current_palette(cx);
        let confirm = confirm.clone();
        let width =
            (window.viewport_size().width - scaled_px(32., cx)).clamp(px(1.), scaled_px(440., cx));
        dialog
            .w(width)
            .p_5()
            .bg(palette.elevated)
            .border_color(palette.border)
            .text_color(palette.text)
            .close_button(false)
            .title(tr_static(title))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex_shrink_0()
                    .whitespace_normal()
                    .text_sm()
                    .line_height(rems(1.3125))
                    .text_color(palette.text_secondary)
                    .child(detail.clone()),
            )
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("storage-cancel")
                            .label(tr("Отмена"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("storage-confirm")
                            .primary()
                            .label(tr_static(action))
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                confirm(cx);
                            }),
                    ),
            )
    });
}
