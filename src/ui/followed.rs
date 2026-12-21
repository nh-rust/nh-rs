//! Экран «Подписки» (§3 `AGENTS.md`, этап 9b «отслеживание авторов и групп»).
//!
//! Данные — локальное хранилище ([`crate::store`]): отслеживаемые теги
//! (авторы, группы) читаются из `data_dir/followed.json` при создании
//! экрана. Клик по строке фиксирует
//! [`tag_selected`](FollowedView::take_tag_selected) — AppView открывает
//! Library в режиме «галереи с тегом» (`GET /galleries/tagged`); у строки
//! есть «Не следить» (удаляет отметку из хранилища).
//!
//! Ограничение API: push-уведомлений о новых работах отслеживаемых авторов
//! и групп нет — список служит для ручной проверки: открыть тег и посмотреть
//! новые галереи самостоятельно (об этом предупреждает подпись на экране).
//!
//! Флаги `tag_selected`/`back` забирает AppView (паттерн §6.2: notify → take).

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};

use crate::api::models::Tag;
use crate::store::{self, FollowedEntry};
use crate::ui::theme::current_palette;

/// Экран отслеживаемых авторов и групп (этап 9b).
pub struct FollowedView {
    /// Отслеживаемые теги (свежие сверху — порядок записи).
    entries: Vec<FollowedEntry>,
    /// Выбран тег (AppView забирает через `take_tag_selected`).
    tag_selected: Option<Tag>,
    /// Запрошен возврат (AppView забирает через `take_back`).
    back: bool,
}

impl FollowedView {
    /// Создаёт экран и читает хранилище (локальный файл — быстро, синхронно;
    /// битый файл уже обработан [`crate::store`]).
    pub fn new() -> Self {
        Self::with_entries(store::load_followed())
    }

    /// Создаёт экран с готовым списком (тесты и перезагрузка после изменений).
    fn with_entries(entries: Vec<FollowedEntry>) -> Self {
        Self {
            entries,
            tag_selected: None,
            back: false,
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

    /// Снимает отслеживание тега (кнопка «Не следить» в строке списка).
    fn unfollow(&mut self, tag_id: u64, cx: &mut Context<Self>) {
        if let Err(err) = store::remove_followed(tag_id) {
            tracing::warn!(%err, "не удалось снять отслеживание тега");
        }
        self.entries = store::load_followed();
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);

        let header = h_flex()
            .p_4()
            .items_center()
            .gap_2()
            .child(
                Button::new("followed-back")
                    .label("← Назад")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    })),
            )
            .child(div().text_lg().child("Подписки"));

        let note = div()
            .px_4()
            .pb_2()
            .text_sm()
            .text_color(palette.text_secondary)
            .child("API не присылает уведомления о новых работах — открывайте тег, чтобы проверить обновления вручную.");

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
                .map(|entry| {
                    let tag_id = entry.tag_id;
                    let tag = Self::tag_from_entry(entry);
                    div()
                        .cursor_pointer()
                        .id(("followed-row", tag_id))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .hover(|el| el.bg(palette.elevated))
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_sm().flex_1().child(entry.name.clone()))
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
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.unfollow(tag_id, cx);
                                        })),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.tag_selected = Some(tag.clone());
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect::<Vec<_>>();
            div()
                .flex_1()
                .overflow_y_scrollbar()
                .flex()
                .flex_col()
                .gap_0()
                .p_4()
                .children(rows)
                .into_any_element()
        };

        v_flex().size_full().child(header).child(note).child(body)
    }
}

#[cfg(test)]
mod tests {
    // Точечный импорт: `use super::*` тянет макросы GPUI и упирается в
    // recursion limit при развёртке `#[test]`.
    use super::FollowedView;
    use crate::store::FollowedEntry;
    use gpui::AppContext;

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
        };
        let tag = FollowedView::tag_from_entry(&entry);
        assert_eq!(tag.id, 42);
        assert_eq!(tag.tag_type, "group");
        assert_eq!(tag.name, "Group Answer");
    }
}
