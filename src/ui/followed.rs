//! Экран «Подписки» (§3 `AGENTS.md`, этап 9b «отслеживание авторов и групп»).
//!
//! Ручная проверка подписок: один последовательный проход по всем страницам
//! с сохранёнными фильтрами. Ошибка не заменяет предыдущий снимок.

use super::library::RequestPlan;
use super::shelf;
use crate::api::{ApiError, ApiHandle};
use crate::settings::{Filters, Settings};
use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::Button;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};
use std::collections::BTreeSet;
use std::time::Duration;

use crate::api::models::Tag;
use crate::store::{self, FollowedEntry};
use crate::ui::theme::current_palette;

const SUBSCRIPTIONS_PER_PAGE: usize = 30;

/// Загружаем только метаданные списка. Не публикуем частичный результат.
async fn scan(
    api: &ApiHandle,
    plan: &RequestPlan,
    executor: &BackgroundExecutor,
) -> Result<BTreeSet<u64>, ApiError> {
    let mut ids = BTreeSet::new();
    let mut page = 1;
    loop {
        let response = plan.request(api, page, 100).await?;
        let last = response
            .num_pages
            .or_else(|| {
                response
                    .total
                    .zip(response.per_page)
                    .map(|(n, size)| n.div_ceil(u64::from(size.max(1))) as u32)
            })
            .unwrap_or(1);
        ids.extend(response.result.into_iter().map(|g| g.id));
        if page >= last {
            return Ok(ids);
        }
        page += 1;
        executor.timer(Duration::from_millis(550)).await;
    }
}

/// Экран отслеживаемых авторов и групп (этап 9b).
pub struct FollowedView {
    /// Отслеживаемые теги (свежие сверху — порядок записи).
    entries: Vec<FollowedEntry>,
    page: usize,
    /// Выбран тег (AppView забирает через `take_tag_selected`).
    tag_selected: Option<Tag>,
    /// Запрошен возврат (AppView забирает через `take_back`).
    back: bool,
    check: Option<Task<()>>,
    api: Option<ApiHandle>,
    status: String,
    rejected: bool,
}

impl FollowedView {
    /// Создаёт экран и читает хранилище (локальный файл — быстро, синхронно;
    /// битый файл уже обработан [`crate::store`]).
    pub fn new(api: ApiHandle) -> Self {
        let mut view = Self::with_entries(store::load_followed());
        view.api = Some(api);
        view
    }

    /// Создаёт экран с готовым списком (тесты и перезагрузка после изменений).
    fn with_entries(entries: Vec<FollowedEntry>) -> Self {
        Self {
            entries,
            page: 0,
            tag_selected: None,
            back: false,
            check: None,
            api: None,
            status: String::new(),
            rejected: false,
        }
    }

    /// Забирает выбранный тег (AppView: открыть галереи с тегом).
    pub fn take_tag_selected(&mut self) -> Option<Tag> {
        std::mem::take(&mut self.tag_selected)
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    pub(crate) fn state(&self) -> (bool, String) {
        (self.check.is_some(), self.status.clone())
    }
    fn last_page(&self) -> usize {
        self.entries.len().saturating_sub(1) / SUBSCRIPTIONS_PER_PAGE
    }

    fn reload_entries(&mut self) {
        self.entries = store::load_followed();
        self.page = self.page.min(self.last_page());
    }

    pub(crate) fn take_key_rejected(&mut self) -> bool {
        std::mem::take(&mut self.rejected)
    }
    pub(crate) fn filters(&self, id: u64) -> Filters {
        self.entries
            .iter()
            .find(|e| e.tag_id == id)
            .and_then(|e| e.filters.clone())
            .unwrap_or_else(|| Settings::load().filters)
    }
    pub(crate) fn acknowledge(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.tag_id == id)
            && !entry.snapshot.unread.is_empty()
        {
            let unread = std::mem::take(&mut entry.snapshot.unread);
            if store::save_followed(&self.entries).is_err() {
                self.entries
                    .iter_mut()
                    .find(|e| e.tag_id == id)
                    .unwrap()
                    .snapshot
                    .unread = unread;
                self.status = "Не удалось сохранить отметку о просмотре".into();
            }
            cx.notify();
        }
    }
    pub(crate) fn toggle(&mut self, tag: Tag, api: ApiHandle, cx: &mut Context<Self>) {
        if self.check.is_some() {
            return;
        }
        match store::toggle_followed(tag.id, &tag.tag_type, &tag.name) {
            Ok(added) => {
                self.reload_entries();
                if added {
                    self.refresh(api, Some(tag.id), cx);
                    return;
                }
                self.status = "Подписка удалена".into();
            }
            Err(_) => self.status = "Не удалось изменить подписку".into(),
        }
        cx.notify();
    }
    fn refresh(&mut self, api: ApiHandle, only: Option<u64>, cx: &mut Context<Self>) {
        if self.check.is_some() {
            return;
        }
        let targets: Vec<_> = self
            .entries
            .iter()
            .filter(|e| only.is_none_or(|id| id == e.tag_id))
            .map(|entry| (Self::tag_from_entry(entry), self.filters(entry.tag_id)))
            .collect();
        let total = targets.len();
        if total == 0 {
            return;
        }
        let executor = cx.background_executor().clone();
        self.check = Some(cx.spawn(async move |this, cx| {
            let mut errors = Vec::new();
            let mut completed = 0;
            for (index, (tag, filters)) in targets.into_iter().enumerate() {
                if index > 0 {
                    executor.timer(Duration::from_millis(550)).await;
                }
                if this
                    .update(cx, |view, cx| {
                        view.status = format!("Проверка {}/{} · {}", index + 1, total, tag.name);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
                let plan = RequestPlan::for_tag(&tag, &filters);
                match scan(&api, &plan, &executor).await {
                    Ok(ids) => {
                        let updated = this.update(cx, |view, cx| {
                            let Some(entry) = view.entries.iter_mut().find(|e| e.tag_id == tag.id)
                            else {
                                return false;
                            };
                            entry.filters = Some(filters);
                            entry.snapshot.apply(ids);
                            if store::save_followed(&view.entries).is_err() {
                                view.reload_entries();
                                return false;
                            }
                            cx.notify();
                            true
                        });
                        match updated {
                            Ok(true) => completed += 1,
                            Ok(false) => {
                                errors.push("Не удалось записать подписки".into());
                                break;
                            }
                            Err(_) => return,
                        }
                    }
                    Err(err) => {
                        errors.push(format!("{}: {}", tag.name, err.user_message()));
                        if matches!(err, ApiError::Unauthorized(_)) {
                            let _ = this.update(cx, |view, _| view.rejected = true);
                            break;
                        }
                        if matches!(err, ApiError::RateLimited { .. }) {
                            break;
                        }
                    }
                }
            }
            let _ = this.update(cx, |view, cx| {
                view.check = None;
                view.status = if errors.is_empty() {
                    if only.is_some() {
                        "Подписка сохранена".into()
                    } else {
                        format!("Проверено: {completed} из {total}")
                    }
                } else {
                    format!("Проверено: {completed} из {total}. {}", errors.join("; "))
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Снимает отслеживание тега (кнопка «Не следить» в строке списка).
    fn unfollow(&mut self, tag_id: u64, cx: &mut Context<Self>) {
        if self.check.is_some() {
            return;
        }
        self.status.clear();
        if let Err(err) = store::remove_followed(tag_id) {
            self.status = "Не удалось удалить подписку".into();
            tracing::warn!(%err, "не удалось снять отслеживание тега");
        }
        self.reload_entries();
        cx.notify();
    }

    /// Подпись типа тега для строки списка.
    fn type_label(tag_type: &str) -> &'static str {
        match tag_type {
            "artist" => "Автор",
            "group" => "Группа",
            _ => "Тег",
        }
    }

    /// Собирает [`Tag`] из записи хранилища: Library в режиме «по тегу»
    /// использует `id` (запрос) и `name` (заголовок).
    fn tag_from_entry(entry: &FollowedEntry) -> Tag {
        Tag {
            id: entry.tag_id,
            tag_type: entry.tag_type.clone(),
            name: entry.name.clone(),
            slug: String::new(),
            url: String::new(),
            count: 0,
            description: None,
        }
    }
}

impl Render for FollowedView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let padding = super::scale::scaled_px(16., cx);
        let gap = super::scale::scaled_px(4., cx);
        let (columns, _) = shelf::grid_geometry(
            shelf::content_width(window, cx) - padding * 2.,
            gap,
            super::scale::scaled_px(240., cx),
            5,
        );

        let header = h_flex()
            .p(padding)
            .flex_shrink_0()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("followed-back")
                    .label("← Назад")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    })),
            )
            .child(div().text_lg().child("Подписки"))
            .child(div().flex_1())
            .child(
                Button::new("followed-refresh")
                    .label(if self.check.is_some() {
                        "Проверяю…"
                    } else {
                        "Обновить"
                    })
                    .disabled(self.check.is_some() || self.entries.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(api) = this.api.clone() {
                            this.refresh(api, None, cx);
                        }
                    })),
            )
            .child(
                Button::new("followed-export")
                    .label("Экспорт JSON")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let prompt = cx.prompt_for_paths(PathPromptOptions {
                            files: false,
                            directories: true,
                            multiple: false,
                            prompt: Some("Выбрать папку для экспорта подписок".into()),
                        });
                        let entries = this.entries.clone();
                        cx.spawn(async move |this, cx| {
                            let result = match prompt.await {
                                Ok(Ok(Some(paths))) => paths
                                    .into_iter()
                                    .next()
                                    .map(|dir| {
                                        std::fs::write(
                                            dir.join("nh-rs-followed.json"),
                                            serde_json::to_vec_pretty(&entries).unwrap_or_default(),
                                        )
                                    })
                                    .transpose(),
                                _ => return,
                            };
                            let _ = this.update(cx, |view, cx| {
                                view.status = match result {
                                    Ok(Some(_)) => "Подписки экспортированы".into(),
                                    Ok(None) => "Не выбрана папка".into(),
                                    Err(_) => "Не удалось экспортировать подписки".into(),
                                };
                                cx.notify();
                            });
                        })
                        .detach();
                    })),
            )
            .child(
                Button::new("followed-import")
                    .label("Импорт JSON")
                    .on_click(cx.listener(|_this, _, _, cx| {
                        let prompt = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: Some("Выбрать JSON подписок".into()),
                        });
                        cx.spawn(async move |this, cx| {
                            let path = match prompt.await {
                                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                                _ => return,
                            };
                            let result = path
                                .ok_or_else(|| std::io::Error::other("не выбран файл"))
                                .and_then(std::fs::read)
                                .and_then(|bytes| {
                                    serde_json::from_slice::<Vec<FollowedEntry>>(&bytes)
                                        .map_err(std::io::Error::other)
                                })
                                .and_then(store::import_followed);
                            let _ = this.update(cx, |view, cx| {
                                view.status = match result {
                                    Ok(count) => format!("Импортировано подписок: {count}"),
                                    Err(_) => "Не удалось импортировать JSON подписок".into(),
                                };
                                view.reload_entries();
                                cx.notify();
                            });
                        })
                        .detach();
                    })),
            );

        let note = div()
            .px_4()
            .pb_2()
            .text_sm()
            .text_color(palette.text_secondary)
            .child(if self.status.is_empty() {
                "Проверка использует фильтры на момент подписки.".to_owned()
            } else {
                self.status.clone()
            });

        let body = if self.entries.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_sm().text_color(palette.text_secondary).child(
                    "Пока нет подписок. На экране «Теги» (вкладки «Авторы» и \
                             «Группы») отметьте теги кнопкой «Следить».",
                ))
                .into_any_element()
        } else {
            let rows = self
                .entries
                .iter()
                .skip(self.page * SUBSCRIPTIONS_PER_PAGE)
                .take(SUBSCRIPTIONS_PER_PAGE)
                .map(|entry| {
                    let tag_id = entry.tag_id;
                    let tag = Self::tag_from_entry(entry);
                    div()
                        .cursor_pointer()
                        .w_full()
                        .min_w_0()
                        .id(("followed-row", tag_id))
                        .debug_selector(|| format!("followed-cell-{tag_id}"))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .hover(|el| el.bg(palette.elevated))
                        .child(
                            v_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .min_w_0()
                                        .w_full()
                                        .whitespace_normal()
                                        .text_center()
                                        .child(entry.name.clone()),
                                )
                                .when(!entry.snapshot.unread.is_empty(), |el| {
                                    el.child(
                                        h_flex()
                                            .flex_shrink_0()
                                            .gap_1()
                                            .px_2()
                                            .py_1()
                                            .rounded_full()
                                            .bg(palette.accent_muted)
                                            .text_sm()
                                            .text_color(palette.text)
                                            .child(
                                                shelf::icon(shelf::BELL, cx)
                                                    .text_color(palette.accent_hover),
                                            )
                                            .child(entry.snapshot.unread.len().to_string()),
                                    )
                                })
                                .child(div().text_xs().text_color(palette.text_secondary).child(
                                    entry.snapshot.works.as_ref().map_or_else(
                                        || "Нужна проверка".into(),
                                        |ids| format!("Работ: {}", ids.len()),
                                    ),
                                ))
                                .child(div().text_sm().text_color(palette.text_secondary).child(
                                    format!(
                                        "{} · {}",
                                        Self::type_label(&entry.tag_type),
                                        store::format_unix_date(entry.added_at)
                                    ),
                                ))
                                .child(
                                    Button::new(format!("followed-unfollow-{tag_id}"))
                                        .label("Не следить")
                                        .disabled(self.check.is_some())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.unfollow(tag_id, cx);
                                        })),
                                ),
                        )
                        .tooltip({
                            let name = entry.name.clone();
                            move |window, cx| {
                                gpui_component::tooltip::Tooltip::new(name.clone())
                                    .build(window, cx)
                            }
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.tag_selected = Some(tag.clone());
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect::<Vec<_>>();
            div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .id(("followed-grid-scroll", self.page))
                .child(
                    div()
                        .w_full()
                        .p(padding)
                        .debug_selector(|| "followed-grid".into())
                        .grid()
                        .grid_cols(columns as u16)
                        .items_start()
                        .gap(gap)
                        .children(rows),
                )
                .into_any_element()
        };

        let last_page = self.last_page();
        v_flex()
            .size_full()
            .child(header)
            .child(note)
            .child(body)
            .when(last_page > 0, |view| {
                view.child(
                    h_flex()
                        .p(padding)
                        .gap_2()
                        .flex_shrink_0()
                        .justify_center()
                        .child(
                            Button::new("followed-prev-page")
                                .label("‹")
                                .accessibility_label("Предыдущая страница подписок")
                                .disabled(self.page == 0)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.page = this.page.saturating_sub(1);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_sm().child(format!(
                            "Стр. {} / {}",
                            self.page + 1,
                            last_page + 1
                        )))
                        .child(
                            Button::new("followed-next-page")
                                .label("›")
                                .accessibility_label("Следующая страница подписок")
                                .disabled(self.page == last_page)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.page = (this.page + 1).min(this.last_page());
                                    cx.notify();
                                })),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    // Точечный импорт: `use super::*` тянет макросы GPUI и упирается в
    // recursion limit при развёртке `#[test]`.
    use super::FollowedView;
    use crate::store::FollowedEntry;
    use gpui::AppContext;

    #[cfg(debug_assertions)]
    #[gpui::test]
    async fn subscriptions_keep_thirty_entries_when_grid_reflows(cx: &mut gpui::TestAppContext) {
        use gpui::{ParentElement, Render, Styled, div, px, size};

        struct Content(gpui::Entity<FollowedView>);
        impl Render for Content {
            fn render(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
            ) -> impl gpui::IntoElement {
                div()
                    .h_full()
                    .w(crate::ui::shelf::content_width(window, cx))
                    .child(self.0.clone())
            }
        }

        cx.update(gpui_component::init);
        let (content, cx) = cx.add_window_view(|_, cx| {
            let entries = (1..=31)
                .map(|tag_id| FollowedEntry {
                    tag_id,
                    tag_type: "artist".into(),
                    name: format!("Author {tag_id}"),
                    added_at: 0,
                    filters: None,
                    snapshot: Default::default(),
                })
                .collect();
            Content(cx.new(|_| FollowedView::with_entries(entries)))
        });
        cx.simulate_resize(size(px(1920.), px(1400.)));
        cx.update(|window, app| {
            let _ = window.draw(app);
        });
        let grid = cx.debug_bounds("followed-grid").unwrap();
        let first = cx.debug_bounds("followed-cell-1").unwrap();
        let fifth = cx.debug_bounds("followed-cell-5").unwrap();
        let sixth = cx.debug_bounds("followed-cell-6").unwrap();
        assert_eq!(first.origin.y, fifth.origin.y);
        assert!((fifth.right() - (grid.right() - px(16.))).abs() <= px(1.));
        assert_eq!(first.origin.x, sixth.origin.x);
        assert!(sixth.origin.y > first.origin.y);
        assert!(cx.debug_bounds("followed-cell-30").is_some());
        assert!(cx.debug_bounds("followed-cell-31").is_none());

        cx.simulate_resize(size(px(560.), px(1400.)));
        cx.update(|window, app| {
            let _ = window.draw(app);
        });
        let first = cx.debug_bounds("followed-cell-1").unwrap();
        let second = cx.debug_bounds("followed-cell-2").unwrap();
        assert_eq!(first.origin.x, second.origin.x);
        assert!(first.origin.y < second.origin.y);

        cx.update(|window, app| {
            let followed = content.read(app).0.clone();
            followed.update(app, |view, cx| {
                view.page = view.last_page();
                cx.notify();
            });
            let _ = window.draw(app);
        });
        assert!(cx.debug_bounds("followed-cell-31").is_some());
        assert!(cx.debug_bounds("followed-cell-1").is_none());
    }

    /// Флаги `tag_selected`/`back` забираются один раз (паттерн §6.2).
    #[gpui::test]
    async fn followed_view_flags_are_taken_once(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let view = cx.new(|_cx| FollowedView::with_entries(Vec::new()));
        view.update(cx, |view, _| {
            assert!(view.take_tag_selected().is_none());
            assert!(!view.take_back());
            view.tag_selected = Some(crate::api::models::Tag {
                id: 1,
                tag_type: "artist".into(),
                name: "fixture".into(),
                slug: String::new(),
                url: String::new(),
                count: 0,
                description: None,
            });
            view.back = true;
        });
        view.update(cx, |view, _| {
            let tag = view.take_tag_selected().expect("тег должен забираться");
            assert_eq!(tag.id, 1);
            assert!(view.take_tag_selected().is_none());
            assert!(view.take_back());
            assert!(!view.take_back());
        });
    }

    #[tokio::test]
    async fn filtered_subscription_preserves_author_scope() {
        use crate::api::{
            ApiHandle, TagType,
            mock::{MockMangaApi, mock_tags},
        };
        use crate::settings::{Filters, PageFilter, PageOp};
        let api: ApiHandle = std::sync::Arc::new(MockMangaApi::new());
        for ty in [TagType::Artist, TagType::Group] {
            let tag = mock_tags(ty).remove(0);
            let mut filters = Filters {
                pages: Some(PageFilter {
                    op: PageOp::AtLeast,
                    count: 2,
                }),
                ..Default::default()
            };
            let plan = super::RequestPlan::for_tag(&tag, &filters);
            let result = plan.request(&api, 1, 100).await.unwrap();
            assert!(!result.result.is_empty());
            assert!(
                result
                    .result
                    .iter()
                    .all(|work| work.tag_ids.contains(&tag.id))
            );
            filters.pages.as_mut().unwrap().count = 3;
            let plan = super::RequestPlan::for_tag(&tag, &filters);
            assert!(plan.request(&api, 1, 100).await.unwrap().result.is_empty());
        }
    }

    /// Пустое состояние: без записей список пуст, подписи типов корректны.
    #[test]
    fn followed_view_empty_and_type_labels() {
        let view = FollowedView::with_entries(Vec::new());
        assert!(view.entries.is_empty());
        assert_eq!(FollowedView::type_label("artist"), "Автор");
        assert_eq!(FollowedView::type_label("group"), "Группа");
        assert_eq!(FollowedView::type_label("unknown"), "Тег");
    }

    /// [`FollowedView::tag_from_entry`](FollowedView) переносит id, тип и имя.
    #[test]
    fn followed_entry_converts_to_tag() {
        let entry = FollowedEntry {
            tag_id: 42,
            tag_type: "group".into(),
            name: "Group Answer".into(),
            added_at: 0,
            filters: None,
            snapshot: Default::default(),
        };
        let tag = FollowedView::tag_from_entry(&entry);
        assert_eq!(tag.id, 42);
        assert_eq!(tag.tag_type, "group");
        assert_eq!(tag.name, "Group Answer");
    }
}
