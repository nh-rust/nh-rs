//! Пакетное разрешение тегов каталога и локальные фильтры подборки.

use std::collections::{HashMap, HashSet};

use crate::api::Tag;
use crate::settings::{Filters, PageOp};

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
