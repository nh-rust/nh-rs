//! Пакетное разрешение тегов и общие строки метаданных карточки.

use std::collections::{HashMap, HashSet};

use gpui::prelude::*;
use gpui::*;
use gpui_component::{h_flex, v_flex};

use crate::api::Tag;
use crate::settings::{Filters, PageOp};

use super::i18n::{tr, tr_static};
use super::theme::current_palette;

/// Успешно полученные теги и ID, отсутствовавшие в успешном пакетном ответе.
#[derive(Default)]
pub(super) struct TagCache(HashMap<u64, Option<Tag>>);

impl TagCache {
    pub(super) fn missing(&self, ids: impl Iterator<Item = u64>) -> Vec<u64> {
        let mut seen = HashSet::new();
        ids.filter(|id| !self.0.contains_key(id) && seen.insert(*id))
            .collect()
    }

    pub(super) fn complete(&self, ids: &[u64]) -> bool {
        ids.iter()
            .all(|id| self.0.get(id).is_some_and(Option::is_some))
    }

    pub(super) fn tags(&self, ids: &[u64]) -> Vec<Tag> {
        let mut seen = HashSet::new();
        ids.iter()
            .filter(|id| seen.insert(**id))
            .filter_map(|id| self.0.get(id)?.clone())
            .collect()
    }

    pub(super) fn remember(&mut self, requested: &[u64], tags: Vec<Tag>) {
        for id in requested {
            self.0.entry(*id).or_insert(None);
        }
        for tag in tags.into_iter().filter(|tag| !tag.name.trim().is_empty()) {
            self.0.insert(tag.id, Some(tag));
        }
    }
}

/// Для «Популярно сейчас» сервер не принимает фильтры: сохраняем порядок и фильтруем локально.
pub(super) fn matches_pages(filters: &Filters, count: u32) -> bool {
    filters.pages.is_none_or(|filter| match filter.op {
        PageOp::Greater => count > filter.count,
        PageOp::AtLeast => count >= filter.count,
        PageOp::Less => count < filter.count,
        PageOp::AtMost => count <= filter.count,
        PageOp::Equal => count == filter.count,
    })
}

pub(super) fn matches_tags(filters: &Filters, tags: &[Tag], complete: bool) -> bool {
    let matches = |tag: &Tag, value: &str| {
        let value = value.trim().to_lowercase();
        tag.slug.to_lowercase() == value
            || tag.name.to_lowercase() == value
            || tag.name.to_lowercase().replace(' ', "-") == value
    };
    let language_matches = filters
        .language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_none_or(|language| {
            tags.iter()
                .any(|tag| tag.tag_type == "language" && matches(tag, language))
        });
    let exclusions_pass = filters
        .exclude_tags
        .iter()
        .filter(|slug| !slug.trim().is_empty())
        .all(|slug| {
            complete
                && !tags
                    .iter()
                    .any(|tag| tag.tag_type == "tag" && matches(tag, slug))
        });
    language_matches && exclusions_pass
}

/// Показывает именованные группы, пародии и персонажей, затем прочие теги.
pub(super) fn render<T: 'static>(
    tags: &[Tag],
    expanded: bool,
    limit: usize,
    select: fn(&mut T, Tag),
    toggle: impl Fn(&mut T) + 'static,
    cx: &mut Context<T>,
) -> Div {
    let palette = current_palette(cx);
    let mut meta = v_flex().min_w_0().gap_1().text_xs();
    for (kind, label) in [
        ("group", "Группа:"),
        ("parody", "Пародия:"),
        ("character", "Персонажи:"),
    ] {
        let mut matching = tags.iter().filter(|tag| tag.tag_type == kind).peekable();
        if matching.peek().is_some() {
            meta = meta.child(
                h_flex()
                    .flex_wrap()
                    .gap_x_1()
                    .min_w_0()
                    .child(div().text_color(palette.text_secondary).child(tr(label)))
                    .children(
                        matching.map(|tag| super::artists::tag_link(tag.clone(), select, cx)),
                    ),
            );
        }
    }
    let other: Vec<_> = tags
        .iter()
        .filter(|tag| {
            !matches!(
                tag.tag_type.as_str(),
                "artist" | "group" | "parody" | "character"
            )
        })
        .collect();
    let shown = if expanded { other.len() } else { limit };
    meta = meta.child(
        h_flex().flex_wrap().gap_x_2().gap_y_1().min_w_0().children(
            other
                .iter()
                .take(shown)
                .map(|tag| super::artists::tag_link((*tag).clone(), select, cx)),
        ),
    );
    if other.len() > limit {
        let toggle = std::rc::Rc::new(toggle);
        let click_toggle = toggle.clone();
        meta = meta.child(
            div()
                .id("card-more-tags")
                .role(Role::Button)
                .tab_index(0)
                .cursor_pointer()
                .text_color(palette.text_secondary)
                .hover(|el| el.text_color(palette.accent_hover).underline())
                .child(tr_static(if expanded {
                    "Свернуть теги"
                } else {
                    "Ещё теги"
                }))
                .on_click(cx.listener(move |view, _, _, cx| {
                    cx.stop_propagation();
                    click_toggle(view);
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        cx.stop_propagation();
                        toggle(view);
                        cx.notify();
                    }
                })),
        );
    }
    meta
}

pub(super) fn toggle_expanded(expanded: &mut HashSet<u64>, id: u64) {
    if !expanded.remove(&id) {
        expanded.insert(id);
    }
}
