//! Кликабельные имена авторов на карточках и в деталях.
use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use std::collections::HashMap;
use std::time::Duration;

use super::theme::current_palette;
use crate::api::{ApiError, ApiHandle, Tag};
use gpui::prelude::*;
use gpui::*;
use gpui_component::{button::Button, h_flex, tooltip::Tooltip};

const DETAIL_LOOKUP_INTERVAL: Duration = Duration::from_secs(6);

/// Результаты загрузки тегов из деталей. Пустой вектор означает, что в
/// полученных деталях тегов нет; ошибки не кэшируются.
#[derive(Default)]
pub(super) struct ArtistLookup {
    found: HashMap<u64, Vec<Tag>>,
    error: Option<ApiError>,
    retry_at: Option<std::time::Instant>,
}

impl ArtistLookup {
    pub(super) fn get(&self, id: u64) -> Option<&[Tag]> {
        self.found.get(&id).map(Vec::as_slice)
    }

    pub(super) fn error(&self) -> Option<&ApiError> {
        self.error.as_ref()
    }

    pub(super) fn clear_error(&mut self) {
        self.error = None;
    }

    pub(super) fn set_error(&mut self, error: ApiError) {
        if let ApiError::RateLimited { retry_after } = error {
            let delay = retry_after.map_or(DETAIL_LOOKUP_INTERVAL, |secs| {
                Duration::from_secs(secs.max(1))
            });
            self.retry_at = Some(std::time::Instant::now() + delay);
        }
        self.error = Some(error);
    }

    pub(super) fn remember(&mut self, id: u64, tags: Vec<Tag>) -> bool {
        if self.get(id) == Some(tags.as_slice()) {
            return false;
        }
        self.found.insert(id, tags);
        true
    }

    pub(super) fn retry_delay(&self) -> Duration {
        self.retry_at.map_or(Duration::ZERO, |at| {
            at.saturating_duration_since(std::time::Instant::now())
        })
    }

    /// Один повтор после указанной сервером задержки; второй 429 возвращается вызывающему.
    pub(super) async fn with_retry<T>(
        request: impl AsyncFn() -> Result<T, ApiError>,
        executor: &BackgroundExecutor,
    ) -> Result<T, ApiError> {
        match request().await {
            Err(ApiError::RateLimited {
                retry_after: Some(secs),
            }) => {
                executor.timer(Duration::from_secs(secs.max(1))).await;
                request().await
            }
            result => result,
        }
    }

    /// Дозагружает метаданные последовательно. При 429 ждёт Retry-After либо
    /// останавливается; явный повтор обрабатывает только оставшиеся карточки.
    pub(super) async fn fetch<T: 'static>(
        ids: Vec<u64>,
        api: &ApiHandle,
        this: &WeakEntity<T>,
        lookup: impl Fn(&mut T) -> &mut Self,
        cx: &mut AsyncApp,
    ) {
        let mut wait = false;
        for id in ids {
            match this.update(cx, |view, _| lookup(view).get(id).is_some()) {
                Ok(true) => continue,
                Ok(false) => {}
                Err(_) => return,
            }
            if wait {
                cx.background_executor().timer(DETAIL_LOOKUP_INTERVAL).await;
            }
            wait = true;
            let result =
                Self::with_retry(async || api.gallery(id).await, cx.background_executor()).await;
            let stop = matches!(
                result,
                Err(ApiError::RateLimited { .. }
                    | ApiError::Unauthorized(_)
                    | ApiError::Network(_)
                    | ApiError::Connection(_)
                    | ApiError::ProxyAuth)
            );
            if this
                .update(cx, |view, cx| {
                    let lookup = lookup(view);
                    match result {
                        Ok(gallery) => {
                            lookup.remember(id, gallery.tags);
                        }
                        Err(error) => lookup.set_error(error),
                    }
                    cx.notify();
                })
                .is_err()
                || stop
            {
                return;
            }
        }
    }
}

pub(super) fn error_notice(
    message: String,
    retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    h_flex()
        .flex_shrink_0()
        .flex_wrap()
        .px_4()
        .gap_2()
        .child(
            div()
                .text_sm()
                .text_color(current_palette(cx).text_secondary)
                .child(tr_format!(
                    "Не удалось загрузить часть тегов. {message}",
                    "Could not load all tags. {message}"
                )),
        )
        .child(
            Button::new("retry-artists")
                .label(tr("Повторить"))
                .on_click(retry),
        )
}

/// На карточке виден первый автор, в деталях доступны ссылки на всех авторов.
pub(super) fn links<T: 'static>(
    artists: Vec<Tag>,
    details: bool,
    select: fn(&mut T, Tag),
    cx: &mut Context<T>,
) -> AnyElement {
    let palette = current_palette(cx);
    let row = h_flex().w_full().min_w_0().gap_x_1();
    if !details {
        let Some((first, others)) = artists.split_first() else {
            return row.into_any_element();
        };
        let tooltip: SharedString = if others.is_empty() {
            tr_format!("Работы автора {}", "Galleries by {}", first.name)
        } else {
            artists
                .iter()
                .map(|tag| tag.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
        .into();
        return row
            .text_xs()
            .child(link(first.clone(), first.name.clone(), select, cx))
            .when(!others.is_empty(), |row| {
                let remaining = tr_format!("и ещё {}", "and {} more", others.len());
                row.child(
                    div()
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_color(palette.text_secondary)
                        .debug_selector(|| remaining.clone())
                        .child(remaining),
                )
            })
            .id("card-artists")
            .tooltip(move |window, cx| {
                let tooltip = tooltip.clone();
                Tooltip::element(move |_, _| {
                    div()
                        .debug_selector(|| format!("authors: {tooltip}"))
                        .whitespace_normal()
                        .child(tooltip.clone())
                })
                .max_w(rems(24.))
                .build(window, cx)
            })
            .into_any_element();
    }

    let count = artists.len();
    row.text_sm()
        .flex_wrap()
        .child(tr_static(if count == 1 {
            "Автор:"
        } else {
            "Авторы:"
        }))
        .children(artists.into_iter().enumerate().map(|(i, tag)| {
            let label = tr_format!("Работы автора {}", "Galleries by {}", tag.name);
            let text = if i + 1 < count {
                format!("{},", tag.name)
            } else {
                tag.name.clone()
            };
            link(tag, text, select, cx)
                .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        }))
        .into_any_element()
}

fn link<T: 'static>(
    tag: Tag,
    text: String,
    select: fn(&mut T, Tag),
    cx: &mut Context<T>,
) -> Stateful<Div> {
    let palette = current_palette(cx);
    let keyboard = tag.clone();
    div()
        .id(("artist", tag.id))
        .debug_selector(|| format!("artist-{}", tag.id))
        .min_w_0()
        .max_w_full()
        .truncate()
        .role(Role::Button)
        .aria_label(if tag.is_artist() {
            tr_format!("Работы автора {}", "Galleries by {}", tag.name)
        } else {
            tr_format!("Работы по тегу {}", "Galleries tagged {}", tag.name)
        })
        .tab_index(0)
        .cursor_pointer()
        .text_color(palette.accent)
        .hover(|el| el.text_color(palette.accent_hover).underline())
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
}

pub(super) fn tag_link<T: 'static>(
    tag: Tag,
    select: fn(&mut T, Tag),
    cx: &mut Context<T>,
) -> Stateful<Div> {
    let name = tag.name.clone();
    link(tag, name.clone(), select, cx)
        .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use gpui::{Context, IntoElement, Modifiers, ParentElement, Render, Styled, Window, div, px};
    use std::time::Duration;

    #[derive(Default)]
    struct Card(Option<u64>);

    impl Render for Card {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let artists = (1..)
                .zip(["alp", "beta", "gamma", "delta"])
                .map(|(id, name)| crate::api::models::Tag {
                    id,
                    name: name.into(),
                    tag_type: "artist".into(),
                    slug: String::new(),
                    url: String::new(),
                    count: 0,
                    description: None,
                })
                .collect();
            div().w(px(140.)).child(super::links(
                artists,
                false,
                |card, artist| card.0 = Some(artist.id),
                cx,
            ))
        }
    }

    #[gpui::test]
    fn card_shows_first_artist_and_reveals_full_list_on_hover(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (card, cx) = cx.add_window_view(|_, _| Card::default());
        let first = cx.debug_bounds("artist-1").unwrap();
        let count = cx.debug_bounds("и ещё 3").unwrap();
        assert_eq!(first.center().y, count.center().y);
        assert!(cx.debug_bounds("artist-2").is_none());

        cx.simulate_mouse_move(count.center(), None, Modifiers::none());
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("authors: alp, beta, gamma, delta")
                .is_some()
        );

        cx.simulate_click(first.center(), Modifiers::none());
        assert_eq!(cx.update(|_, app| card.read(app).0), Some(1));
    }
}
