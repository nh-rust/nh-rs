//! nh-rs — desktop manga viewer for the nhentai API (Rust + GPUI).
//!
//! Stage 1 spike: an empty GPUI window with a masked [`Input`] and a [`Button`]
//! from `gpui-component`. Used to verify the working versions of `gpui`,
//! `gpui_platform` and `gpui-component` (see `docs/DEVELOPMENT.md`).

use gpui::prelude::*;
use gpui::*;
use gpui_component::Root;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};

/// Spike view: a masked input (the future API-key field) and a button that
/// counts clicks, proving events and state updates flow through the window.
struct Spike {
    api_key: Entity<InputState>,
    clicks: usize,
}

impl Spike {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            api_key: cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .placeholder("API key")
            }),
            clicks: 0,
        }
    }
}

impl Render for Spike {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_lg().child("nh-rs — stage 1 spike"))
            .child(div().w(px(320.)).child(Input::new(&self.api_key)))
            .child(
                Button::new("spike-check")
                    .primary()
                    .label("Verify and save")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clicks += 1;
                        cx.notify();
                    })),
            )
            .child(div().child(format!("Clicks: {}", self.clicks)))
    }
}

fn main() {
    gpui_platform::application()
        .with_assets(gpui_kit_assets::Assets)
        .run(move |cx| {
            // Must run before any gpui-component feature is used.
            gpui_component::init(cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::centered(None, size(px(480.), px(360.)), cx)),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| Spike::new(window, cx));
                    // Components require their `Root` host as the window root view.
                    cx.new(|cx| Root::new(view, window, cx))
                },
            )
            .detach_and_log_err(cx);
        });
}
