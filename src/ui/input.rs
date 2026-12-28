//! Общие правила завершения редактирования однострочных полей.

use gpui::{
    Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Render, Window, div,
};
use gpui_component::input::{InputEvent, InputState};

/// Updates the placeholder without replacing the input or its draft text.
pub(crate) fn localize_placeholder(
    input: &Entity<InputState>,
    key: &'static str,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    set_placeholder(input, super::i18n::tr_static(key), window, cx);
}

pub(super) fn set_placeholder(
    input: &Entity<InputState>,
    label: impl Into<gpui::SharedString>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let label = label.into();
    if input.read(cx).presentation().placeholder() != &label {
        input.update(cx, |state, cx| state.set_placeholder(label, window, cx));
    }
}

/// Снимает фокус с поля после Enter, не перехватывая его обычные события.
pub(crate) fn blur_on_enter<T: 'static>(
    input: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    cx.subscribe_in(input, window, |_, _, event, window, cx| {
        if matches!(event, InputEvent::PressEnter { .. }) {
            window.blur(cx);
        }
    })
    .detach();
}

/// Оборачивает поле и снимает с него фокус при ЛКМ снаружи. Клик по другим
/// полям, кнопкам или самому приложению продолжает обрабатываться штатно.
pub(crate) fn blur_on_outside<T: Render + 'static>(
    input: Entity<InputState>,
    child: impl IntoElement,
    cx: &mut Context<T>,
) -> impl IntoElement {
    div()
        .on_mouse_down_out(cx.listener(move |_, _, window, cx| {
            if input.read(cx).focus_handle(cx).is_focused(window) {
                window.blur(cx);
            }
        }))
        .child(child)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Context, Focusable, Modifiers, Styled, TestAppContext, px};
    use gpui_component::input::Input;

    struct Probe(Entity<InputState>);

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            gpui::div()
                .size_full()
                .child(blur_on_outside(
                    self.0.clone(),
                    gpui::div()
                        .id("probe-input")
                        .debug_selector(|| "probe-input".into())
                        .w(px(180.))
                        .child(Input::new(&self.0)),
                    cx,
                ))
                .child(
                    gpui::div()
                        .id("probe-outside")
                        .debug_selector(|| "probe-outside".into())
                        .mt_8()
                        .w(px(180.))
                        .h(px(48.)),
                )
        }
    }

    #[gpui::test]
    fn input_blurs_on_enter_and_click_outside_but_not_inside(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (view, cx) = cx.add_window_view(|window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx));
            blur_on_enter(&input, window, cx);
            Probe(input)
        });
        let input = cx.update(|_, app| view.read(app).0.clone());

        let input_bounds = cx.debug_bounds("probe-input").expect("input was rendered");
        let outside_bounds = cx
            .debug_bounds("probe-outside")
            .expect("outside target was rendered");

        cx.simulate_click(input_bounds.center(), Modifiers::default());
        assert!(cx.update(|window, app| input.read(app).focus_handle(app).is_focused(window)));

        cx.simulate_click(outside_bounds.center(), Modifiers::default());
        assert!(!cx.update(|window, app| input.read(app).focus_handle(app).is_focused(window)));

        cx.simulate_click(input_bounds.center(), Modifiers::default());
        assert!(cx.update(|window, app| input.read(app).focus_handle(app).is_focused(window)));
        cx.simulate_keystrokes("enter");
        assert!(!cx.update(|window, app| input.read(app).focus_handle(app).is_focused(window)));
    }
}
