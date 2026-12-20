//! Экран Library (§3 `AGENTS.md`, этап 3): каталог и поиск галерей.
//!
//! Реализация на `MockMangaApi` (`mock::mock_galleries`): список галерей,
//! поиск по названию, пагинация (25 на страницу — как в реальном API,
//! `/galleries/search` всегда отдаёт 25). Все данные — нейтральные
//! заглушки, без контента реального сервиса (раздел 16 `AGENTS.md`).
//!
//! Список — `gpui-component::List` с встроенным полем поиска
//! (`searchable`): поиск фильтрует галереи по названию и сбрасывает
//! страницу на первую. Элемент списка (`GalleryDelegate::render_item`) —
//! [`ListItem`] с названием и числом страниц; клик или Enter подтверждает
//! выбор (`ListEvent::Confirm`), что навигирует в Details. Пагинация —
//! кнопки «‹» / «›» в шапке экрана ([`LibraryView`]).

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::IndexPath;
use gpui_component::button::Button;
use gpui_component::list::{ListDelegate, ListItem, ListState};
use gpui_component::{h_flex, v_flex};

use crate::api::mock::mock_galleries;
use crate::api::models::Gallery;

/// Высота строки списка галерей (px). Все элементы должны быть одной высоты.
const ROW_HEIGHT: Pixels = px(56.);

/// Галерей на страницу списка (как в реальном API: 25).
const PAGE_SIZE: usize = 25;

/// Делегат списка галерей: данные + поведение поиска и пагинации.
///
/// [`ListDelegate`] требует owned-данные и контекст `ListState`; delegate
/// живёт во внутреннем состоянии списка ([`ListState`]), данные — моки
/// (`mock_galleries`), реального контента нет.
pub struct GalleryDelegate {
    /// Полный список (моки); поиск фильтрует по названию.
    all: Vec<Gallery>,
    /// Отфильтрованный поиском список (источник пагинации).
    filtered: Vec<Gallery>,
    /// Текущий запрос поиска.
    query: String,
    /// Текущая страница (0-based).
    page: usize,
}

impl GalleryDelegate {
    /// Создаёт делегат с мок-галереями.
    pub fn new() -> Self {
        let all = mock_galleries();
        Self {
            filtered: all.clone(),
            all,
            query: String::new(),
            page: 0,
        }
    }

    /// Галереи, прошедшие поиск (до пагинации).
    pub fn filtered(&self) -> &[Gallery] {
        &self.filtered
    }

    /// Полное число галерей (до фильтрации).
    pub fn total(&self) -> usize {
        self.all.len()
    }

    /// Число страниц при текущем фильтре (минимум 1).
    pub fn pages_count(&self) -> usize {
        self.filtered.len().div_ceil(PAGE_SIZE).max(1)
    }

    /// Номер текущей страницы (0-based).
    pub fn page(&self) -> usize {
        self.page
    }

    /// Галерея строки списка с учётом текущей страницы (`row` — индекс
    /// видимой строки, не всего отфильтрованного списка). Строки за
    /// пределами страницы (как считает `items_count` делегата) дают `None`.
    pub fn gallery_at(&self, row: usize) -> Option<&Gallery> {
        let start = self.page * PAGE_SIZE;
        let visible = self.filtered.len().saturating_sub(start).min(PAGE_SIZE);
        if row >= visible {
            return None;
        }
        self.filtered.get(start + row)
    }

    /// Переход на следующую страницу (без выхода за пределы).
    pub fn next_page(&mut self) {
        self.page = (self.page + 1).min(self.pages_count() - 1);
    }

    /// Возврат на предыдущую страницу (без выхода за пределы).
    pub fn prev_page(&mut self) {
        self.page = self.page.saturating_sub(1);
    }

    /// Применяет поиск: фильтрует по названию (регистронезависимо) и
    /// сбрасывает страницу на первую. Пустой запрос снимает фильтр.
    pub fn set_query(&mut self, query: &str) {
        let query = query.trim().to_lowercase();
        self.query = query.clone();
        if query.is_empty() {
            self.filtered = self.all.clone();
        } else {
            self.filtered = self
                .all
                .iter()
                .filter(|g| g.title.to_lowercase().contains(&query))
                .cloned()
                .collect();
        }
        // Новый фильтр — всегда с первой страницы.
        self.page = 0;
    }
}

impl ListDelegate for GalleryDelegate {
    type Item = ListItem;

    fn items_count(&self, _section: usize, _cx: &App) -> usize {
        // На страницу попадает не больше PAGE_SIZE галерей.
        self.filtered
            .len()
            .saturating_sub(self.page * PAGE_SIZE)
            .min(PAGE_SIZE)
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let gallery = self.gallery_at(ix.row)?;
        let title = gallery.title.clone();
        let pages = gallery.num_pages;
        Some(
            ListItem::new(gallery.id).h(ROW_HEIGHT).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_base().child(title))
                    .child(div().text_sm().child(format!("{pages} стр."))),
            ),
        )
    }

    fn perform_search(
        &mut self,
        query: &str,
        _window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        self.set_query(query);
        cx.notify();
        Task::ready(())
    }

    fn set_selected_index(
        &mut self,
        _ix: Option<IndexPath>,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) {
    }

    fn item_accessibility_label(&self, ix: IndexPath, _cx: &App) -> Option<SharedString> {
        self.gallery_at(ix.row)
            .map(|g| format!("{} — {} страниц", g.title, g.num_pages).into())
    }
}

/// Экран Library: список галерей с поиском и пагинацией.
///
/// Открытие галереи (клик / Enter) эмитит `ListEvent::Confirm` из состояния
/// списка; AppView подписан на события и навигирует в Details.
pub struct LibraryView {
    list: Entity<ListState<GalleryDelegate>>,
}

impl LibraryView {
    /// Создаёт экран. Поле поиска живёт внутри `ListState` (создаётся в
    /// конструкторе списка, ему нужен `&mut Window` — поэтому конструктор
    /// экрана принимает окно).
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let delegate = GalleryDelegate::new();
        let list = cx.new(|cx| {
            ListState::new(delegate, window, cx)
                .searchable(true)
                .selectable(true)
        });
        Self { list }
    }

    /// Ссылка на состояние списка (для подписки на `ListEvent`).
    pub fn list(&self) -> &Entity<ListState<GalleryDelegate>> {
        &self.list
    }

    /// Переключает страницу списка: обновляет делегат и перерисовывает
    /// и список (`ListState`), и шапку экрана (`LibraryView`).
    fn change_page(&self, next: bool, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| {
            if next {
                list.delegate_mut().next_page();
            } else {
                list.delegate_mut().prev_page();
            }
            cx.notify();
        });
        cx.notify();
    }
}

impl Render for LibraryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let delegate = self.list.read(cx).delegate();
        let shown = delegate.filtered().len();
        let total = delegate.total();
        let page = delegate.page();
        let pages = delegate.pages_count();

        v_flex()
            .size_full()
            .child(div().p_4().text_lg().child("Каталог"))
            .child(
                div()
                    .px_4()
                    .text_sm()
                    .child(format!("Показано {shown} из {total} (моки)")),
            )
            .child(
                h_flex()
                    .px_4()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("library-prev-page")
                            .label("‹")
                            .disabled(page == 0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_page(false, cx);
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child(format!("Стр. {} / {pages}", page + 1)),
                    )
                    .child(
                        Button::new("library-next-page")
                            .label("›")
                            .disabled(page + 1 >= pages)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_page(true, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .child(gpui_component::list::List::new(&self.list)),
            )
    }
}

#[cfg(test)]
mod tests {
    // Точечный импорт: `use super::*` тянет макросы GPUI и упирается в
    // recursion limit при развёртке `#[test]`.
    use super::GalleryDelegate;

    #[test]
    fn pagination_slices_by_page() {
        let mut delegate = GalleryDelegate::new();
        // 30 моков, PAGE_SIZE = 25 → две страницы.
        assert_eq!(delegate.total(), 30);
        assert_eq!(delegate.pages_count(), 2);
        assert_eq!(delegate.page(), 0);
        // На первой странице видно строки 0..24, строка 25 — уже вторая.
        assert!(delegate.gallery_at(0).is_some());
        assert!(delegate.gallery_at(24).is_some());
        assert!(delegate.gallery_at(25).is_none());

        delegate.next_page();
        assert_eq!(delegate.page(), 1);
        // Вторая страница: моки 25..29 (видимые строки 0..4).
        assert!(delegate.gallery_at(0).is_some());
        assert!(delegate.gallery_at(4).is_some());
        assert!(delegate.gallery_at(5).is_none());

        // Выход за пределы не выходит.
        delegate.next_page();
        assert_eq!(delegate.page(), 1);
        delegate.prev_page();
        delegate.prev_page();
        assert_eq!(delegate.page(), 0);
    }

    #[test]
    fn search_filters_and_resets_page() {
        let mut delegate = GalleryDelegate::new();
        delegate.next_page();
        assert_eq!(delegate.page(), 1);

        // Фильтр «gallery 7» оставляет одну запись и сбрасывает страницу.
        delegate.set_query("gallery 7");
        assert_eq!(delegate.page(), 0);
        assert_eq!(delegate.filtered().len(), 1);
        assert_eq!(delegate.filtered()[0].id, 7);
        assert_eq!(delegate.pages_count(), 1);

        // Пустой запрос снимает фильтр.
        delegate.set_query("   ");
        assert_eq!(delegate.filtered().len(), 30);
        assert_eq!(delegate.pages_count(), 2);
    }

    #[test]
    fn gallery_at_is_page_aware() {
        let mut delegate = GalleryDelegate::new();
        let first = delegate.gallery_at(0).expect("row 0").id;
        assert_eq!(first, 1);
        delegate.next_page();
        let second_page_first = delegate.gallery_at(0).expect("row 0 on page 2").id;
        assert_eq!(second_page_first, 26);
    }
}
