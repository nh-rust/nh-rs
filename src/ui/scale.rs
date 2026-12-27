//! Масштаб интерфейса: размеры темы GPUI и собственная геометрия элементов.

use gpui::{App, Global, Pixels, px};
use gpui_component::Theme;

use crate::settings::UiScale;

#[derive(Clone, Copy)]
struct Scale(UiScale);

impl Global for Scale {}

/// Текущий масштаб приложения, в том числе до записи на диск.
pub(super) fn current(cx: &App) -> UiScale {
    cx.try_global::<Scale>()
        .map_or(UiScale::default(), |scale| scale.0)
}

/// Пересчитывает базовый размер элемента в логические пиксели GPUI.
pub(crate) fn scaled_px(value: f32, cx: &App) -> Pixels {
    px(value * current(cx).factor())
}

/// Применяет выбранный масштаб ко всему окну и запрашивает перерисовку.
pub(crate) fn apply(scale: UiScale, cx: &mut App) {
    cx.set_global(Scale(scale));
    refresh_theme(cx);
}

/// Восстанавливает размеры после загрузки конфигурации светлой или тёмной темы.
pub(crate) fn refresh_theme(cx: &mut App) {
    let scale = current(cx);
    Theme::update(cx, |theme| {
        // Root назначает rem по font_size при каждом кадре.
        theme.font_size = px(scale.rem_size());
        theme.mono_font_size = px(13. * scale.factor());
        theme.radius = px(9. * scale.factor());
    });
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use gpui::{
        AppContext, Context, Entity, InteractiveElement, ParentElement, Render, Styled,
        TestAppContext, Window, div, rems,
    };
    use gpui_component::{
        Root,
        button::Button,
        input::{Input, InputState},
        v_flex,
    };

    struct Content(Entity<InputState>);

    impl Render for Content {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui::IntoElement {
            v_flex()
                .items_start()
                .child(
                    div()
                        .debug_selector(|| "heading".into())
                        .text_lg()
                        .line_height(rems(1.5))
                        .child(crate::ui::i18n::tr("Settings")),
                )
                .child(
                    div()
                        .debug_selector(|| "button".into())
                        .child(Button::new("save").label(crate::ui::i18n::tr("Save"))),
                )
                .child(
                    div()
                        .debug_selector(|| "input".into())
                        .w_64()
                        .child(Input::new(&self.0)),
                )
        }
    }

    #[gpui::test]
    fn root_rescales_main_content_after_redraw(cx: &mut TestAppContext) {
        cx.update(|cx| {
            crate::ui::theme::init_components(cx);
            apply(UiScale::Percent100, cx);
        });
        let (_, cx) = cx.add_window_view(|window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx));
            let content = cx.new(|_| Content(input));
            Root::new(content, window, cx)
        });

        for (scale, rem) in [
            (UiScale::Percent100, 16.),
            (UiScale::Percent125, 20.),
            (UiScale::Percent150, 24.),
            (UiScale::Percent100, 16.),
        ] {
            for mode in [
                gpui_component::ThemeMode::Light,
                gpui_component::ThemeMode::Dark,
            ] {
                cx.update(|window, cx| {
                    apply(scale, cx);
                    let _ = window.draw(cx);
                    assert_eq!(window.rem_size(), px(rem));
                });
                cx.update(|window, cx| {
                    Theme::change(mode, None, cx);
                    refresh_theme(cx);
                    let _ = window.draw(cx);
                    assert_eq!(window.rem_size(), px(rem));
                });
                assert_eq!(cx.debug_bounds("button").unwrap().size.height, px(rem * 2.));
                assert_eq!(cx.debug_bounds("input").unwrap().size.height, px(rem * 2.));
                assert_eq!(
                    cx.debug_bounds("heading").unwrap().size.height,
                    px(rem * 1.5)
                );
            }
        }
    }
}
