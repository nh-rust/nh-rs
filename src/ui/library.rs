//! Экран Library (§3 `AGENTS.md`, этап 4): каталог и поиск галерей.
//!
//! Данные берутся из [`MangaApi`](crate::api::MangaApi): каталог
//! (`GET /galleries`) и поиск (`GET /search`) — серверная пагинация
//! (25 элементов на страницу; `/search` всегда отдаёт 25, §2.2). Поиск
//! дебаунсится (300 мс) и защищён счётчиком поколений: ответ на устаревший
//! запрос отбрасывается.
//!
//! Список — `gpui-component::List` с встроенным полем поиска
//! (`searchable`): ввод в него вызывает [`ListDelegate::perform_search`],
//! который запускает загрузку через API. Элемент списка
//! (`GalleryDelegate::render_item`) — [`ListItem`] с названием и числом
//! страниц; клик или Enter подтверждает выбор (`ListEvent::Confirm`), что
//! навигирует в Details. Пагинация — кнопки «‹» / «›» в шапке экрана
//! ([`LibraryView`]). Ошибки загрузки показываются в шапке с кнопкой
//! «Повторить» ([`ApiError::user_message`]).

use std::time::Duration;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::IndexPath;
use gpui_component::button::Button;
use gpui_component::list::{ListDelegate, ListItem, ListState};
use gpui_component::{h_flex, v_flex};

use crate::api::models::{GalleryListItem, Pagination, Tag};
use crate::api::{ApiError, ApiHandle};
use crate::ui::theme::current_palette;

/// Высота строки списка галерей (px). Все элементы должны быть одной высоты.
const ROW_HEIGHT: Pixels = px(56.);

/// Дебаунс поиска (мс): запрос отправляется после паузы в наборе текста.
const SEARCH_DEBOUNCE_MS: u64 = 300;

/// Делегат списка галерей: данные текущей страницы + поведение поиска
/// и пагинации.
///
/// [`ListDelegate`] требует owned-данные и контекст `ListState`; делегат
/// держит только текущую страницу (пагинация серверная), поиск и
/// пагинация выполняются через [`MangaApi`](crate::api::MangaApi).
pub struct GalleryDelegate {
    api: ApiHandle,
    /// Элементы текущей страницы (источник `items_count` и `render_item`).
    items: Vec<GalleryListItem>,
    /// Текущий запрос поиска (пустой — каталог).
    query: String,
    /// Режим «по тегу» (этап 7a): при пустом запросе список загружается
    /// через `GET /galleries/tagged` (`tag_id` этого тега). Непустой запрос
    /// поиска переключает список на `GET /search`; очистка поиска —
    /// возвращает список по тегу.
    tag: Option<Tag>,
    /// Текущая страница (1-based, как в API).
    page: u32,
    /// Всего страниц (если сервис вернул конверт).
    num_pages: Option<u32>,
    /// Всего элементов (если сервис вернул конверт).
    total: Option<u64>,
    /// Поколение запроса: ответы на устаревшие запросы отбрасываются.
    generation: u64,
    /// Идёт запрос (пагинация блокируется, показывается состояние загрузки).
    loading: bool,
    /// Ошибка последнего запроса (для шапки экрана).
    error: Option<ApiError>,
    /// Сервер отклонил ключ (401/403): ленивая валидация (§6, этап 6).
    /// AppView забирает флаг через [`take_key_rejected`](Self::take_key_rejected)
    /// и возвращает пользователя на Onboarding.
    key_rejected: bool,
}

impl GalleryDelegate {
    /// Создаёт делегат для указанного API.
    pub fn new(api: ApiHandle) -> Self {
        Self {
            api,
            items: Vec::new(),
            query: String::new(),
            tag: None,
            page: 1,
            num_pages: None,
            total: None,
            generation: 0,
            loading: false,
            error: None,
            key_rejected: false,
        }
    }

    /// Элементы текущей страницы.
    pub fn items(&self) -> &[GalleryListItem] {
        &self.items
    }

    /// Текущий запрос поиска.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Тег режима «по тегу» (этап 7a; None — каталог/поиск).
    pub fn tag(&self) -> Option<&Tag> {
        self.tag.as_ref()
    }

    /// Текущая страница (1-based).
    pub fn page(&self) -> u32 {
        self.page
    }

    /// Всего страниц (минимум 1; без конверта известна только текущая).
    pub fn pages_count(&self) -> u32 {
        self.num_pages.unwrap_or(1).max(1).max(self.page)
    }

    /// Всего элементов (если известно).
    pub fn total(&self) -> Option<u64> {
        self.total
    }

    /// Идёт ли запрос.
    pub fn loading(&self) -> bool {
        self.loading
    }

    /// Ошибка последнего запроса.
    pub fn error(&self) -> Option<&ApiError> {
        self.error.as_ref()
    }

    /// Можно ли перейти на следующую страницу.
    pub fn can_next(&self) -> bool {
        self.page < self.pages_count()
    }

    /// Можно ли вернуться на предыдущую страницу.
    pub fn can_prev(&self) -> bool {
        self.page > 1
    }

    /// Галерея строки текущего списка (`row` — индекс видимой строки).
    pub fn gallery_at(&self, row: usize) -> Option<&GalleryListItem> {
        self.items.get(row)
    }

    /// Применяет успешно загруженную страницу.
    pub fn apply_page(&mut self, page: Pagination<GalleryListItem>) {
        self.items = page.result;
        self.num_pages = page.num_pages;
        self.total = page.total;
        self.loading = false;
        self.error = None;
    }

    /// Фиксирует ошибку последнего запроса.
    ///
    /// 401/403 дополнительно поднимает флаг [`key_rejected`](Self::key_rejected)
    /// — ленивая валидация ключа (§6, этап 6): AppView удалит ключ и вернёт
    /// пользователя на Onboarding.
    pub fn set_error(&mut self, error: ApiError) {
        self.loading = false;
        if matches!(error, ApiError::Unauthorized(_)) {
            self.key_rejected = true;
        }
        self.error = Some(error);
    }

    /// Забирает флаг «ключ отклонён сервисом» (AppView).
    pub fn take_key_rejected(&mut self) -> bool {
        std::mem::take(&mut self.key_rejected)
    }

    /// Запускает загрузку текущего запроса и страницы (поиск или пагинация).
    ///
    /// Увеличивает поколение: ответы на устаревшие запросы отбрасываются.
    /// Непустой запрос дебаунсится (300 мс). Возвращает Task, который
    /// [`ListState`] дожидается и отменяет при замене новым запросом.
    pub fn fetch(&mut self, cx: &mut Context<ListState<Self>>) -> Task<()> {
        self.generation += 1;
        let request_gen = self.generation;
        self.loading = true;
        self.error = None;

        let api = self.api.clone();
        let query = self.query.clone();
        let tag = self.tag.clone();
        let page = self.page;

        cx.spawn(
            async move |this: WeakEntity<ListState<Self>>, cx: &mut AsyncApp| {
                if !query.is_empty() {
                    // Дебаунс: ждём паузу в наборе, чтобы не дёргать API на
                    // каждый символ.
                    cx.background_executor()
                        .timer(Duration::from_millis(SEARCH_DEBOUNCE_MS))
                        .await;
                }
                // Если уже выдан новый запрос — ответ не нужен.
                let stale = this
                    .update(cx, |list, _| list.delegate_mut().generation != request_gen)
                    .unwrap_or(true);
                if stale {
                    return;
                }
                let result = match (tag.as_ref(), query.is_empty()) {
                    // Режим «по тегу» (этап 7a): пустой запрос — галереи
                    // с тегом (`GET /galleries/tagged`).
                    (Some(tag), true) => api.tagged_galleries(tag.id, page, None).await,
                    (None, true) => api.list_galleries(page, None).await,
                    // Непустой запрос — поиск (перекрывает режим тега).
                    (_, false) => api.search(&query, page).await,
                };
                match result {
                    Ok(page) => {
                        this.update(cx, |list, cx| {
                            let delegate = list.delegate_mut();
                            if delegate.generation == request_gen {
                                delegate.apply_page(page);
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                    Err(err) => {
                        this.update(cx, |list, cx| {
                            let delegate = list.delegate_mut();
                            if delegate.generation == request_gen {
                                delegate.set_error(err);
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                }
            },
        )
    }
}
impl ListDelegate for GalleryDelegate {
    type Item = ListItem;

    fn items_count(&self, _section: usize, _cx: &App) -> usize {
        // Страница целиком — серверная пагинация.
        self.items.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) -> Option<Self::Item> {
        let item = self.items.get(ix.row)?;
        let title = item.display_title().to_string();
        let pages = item.num_pages;
        Some(
            ListItem::new(item.id).h(ROW_HEIGHT).child(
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
        let query = query.trim();
        // Тот же запрос с непустым списком — повторный запуск не нужен
        // (ListState дедуплицирует ввод, защита — для прямых вызовов).
        if query == self.query && !self.items.is_empty() {
            return Task::ready(());
        }
        self.query = query.to_string();
        // Новый запрос — всегда с первой страницы.
        self.page = 1;
        self.fetch(cx)
    }

    fn set_selected_index(
        &mut self,
        _ix: Option<IndexPath>,
        _window: &mut Window,
        _cx: &mut Context<ListState<Self>>,
    ) {
    }

    fn item_accessibility_label(&self, ix: IndexPath, _cx: &App) -> Option<SharedString> {
        self.items
            .get(ix.row)
            .map(|item| format!("{} — {} страниц", item.display_title(), item.num_pages).into())
    }
}

/// Экран Library: список галерей с поиском и пагинацией.
///
/// Открытие галереи (клик / Enter) эмитит `ListEvent::Confirm` из состояния
/// списка; AppView подписан на события и навигирует в Details. Кнопка
/// «Настройки» фиксирует [`settings_requested`](Self::settings_requested);
/// кнопка «Теги» — [`tags_requested`](Self::tags_requested); AppView
/// наблюдает за сущностью и открывает соответствующие экраны (этап 6/7a).
///
/// Режимы списка: каталог (`GET /galleries`, по умолчанию), поиск
/// (`GET /search`) и «по тегу» ([`tagged`](Self::tagged), этап 7a:
/// `GET /galleries/tagged`).
pub struct LibraryView {
    list: Entity<ListState<GalleryDelegate>>,
    /// Запрошено открытие настроек (AppView забирает через
    /// `take_settings_request`).
    settings_requested: bool,
    /// Запрошено открытие экрана «Теги» (AppView забирает через
    /// `take_tags_request`, этап 7a).
    tags_requested: bool,
}

impl LibraryView {
    /// Создаёт экран каталога и запускает загрузку первой страницы.
    ///
    /// Поле поиска живёт внутри `ListState` (создаётся в конструкторе
    /// списка, ему нужен `&mut Window` — поэтому конструктор экрана
    /// принимает окно).
    pub fn new(window: &mut Window, cx: &mut Context<Self>, api: ApiHandle) -> Self {
        Self::build(GalleryDelegate::new(api), window, cx)
    }

    /// Создаёт экран в режиме «по тегу» (этап 7a): список галерей с тегом
    /// загружается через `GET /galleries/tagged`; поиск в поле списка
    /// переключает экран на `GET /search`, очистка поиска — возвращает
    /// список по тегу.
    pub fn tagged(window: &mut Window, cx: &mut Context<Self>, api: ApiHandle, tag: Tag) -> Self {
        let mut delegate = GalleryDelegate::new(api);
        delegate.tag = Some(tag);
        Self::build(delegate, window, cx)
    }

    /// Общая сборка экрана: список + первичная загрузка.
    fn build(delegate: GalleryDelegate, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let list = cx.new(|cx| {
            ListState::new(delegate, window, cx)
                .searchable(true)
                .selectable(true)
        });
        let view = Self {
            list,
            settings_requested: false,
            tags_requested: false,
        };
        // Первичная загрузка: первая страница (каталог, поиск или тег —
        // зависит от делегата).
        view.list
            .update(cx, |list, cx| list.delegate_mut().fetch(cx))
            .detach();
        view
    }

    /// Ссылка на состояние списка (для подписки на `ListEvent`).
    pub fn list(&self) -> &Entity<ListState<GalleryDelegate>> {
        &self.list
    }

    /// Забирает запрос открытия настроек (AppView).
    pub fn take_settings_request(&mut self) -> bool {
        std::mem::take(&mut self.settings_requested)
    }

    /// Забирает запрос открытия экрана «Теги» (AppView, этап 7a).
    pub fn take_tags_request(&mut self) -> bool {
        std::mem::take(&mut self.tags_requested)
    }

    /// Переключает страницу списка: обновляет делегат и перезагружает данные.
    fn change_page(&self, next: bool, cx: &mut Context<Self>) {
        let task = self.list.update(cx, |list, cx| {
            let delegate = list.delegate_mut();
            if next {
                if !delegate.can_next() {
                    return Task::ready(());
                }
                delegate.page += 1;
            } else if delegate.can_prev() {
                delegate.page -= 1;
            } else {
                return Task::ready(());
            }
            delegate.fetch(cx)
        });
        task.detach();
        cx.notify();
    }

    /// Повторяет последний запрос (после ошибки).
    fn retry(&self, cx: &mut Context<Self>) {
        let task = self
            .list
            .update(cx, |list, cx| list.delegate_mut().fetch(cx));
        task.detach();
        cx.notify();
    }
}

impl Render for LibraryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Всё читаем в локальные значения: цепочка билдера с временными
        // заимствованиями и `cx.listener` конфликтует по заимствованию.
        let palette = current_palette(cx);
        let (shown, total, page, pages, loading, can_prev, can_next, error, title) = {
            let delegate = self.list.read(cx).delegate();
            // Заголовок: поиск перекрывает режим тега (этап 7a).
            let title = if !delegate.query().is_empty() {
                "Поиск".to_string()
            } else if let Some(tag) = delegate.tag() {
                format!("Тег: {}", tag.name)
            } else {
                "Каталог".to_string()
            };
            (
                delegate.items().len(),
                delegate.total(),
                delegate.page(),
                delegate.pages_count(),
                delegate.loading(),
                delegate.can_prev(),
                delegate.can_next(),
                delegate.error().map(|err| err.user_message()),
                title,
            )
        };

        let mut header = v_flex()
            .child(
                h_flex()
                    .p_4()
                    .items_center()
                    .gap_2()
                    .child(div().text_lg().child(title))
                    // Прокладка: кнопки прижимаются к правому краю.
                    .child(div().flex_1())
                    .child(
                        // Теги (этап 7a): авторы, группы, теги и т. п.
                        Button::new("library-tags")
                            .label("Теги")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tags_requested = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        // Настройки (этап 6): тема, смена ключа, выход.
                        Button::new("library-settings")
                            .label("Настройки")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_requested = true;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().px_4().text_sm().child(match total {
                Some(total) => format!("Показано {shown} из {total}"),
                None => format!("Показано {shown}"),
            }));

        if let Some(message) = error {
            header = header.child(
                h_flex()
                    .px_4()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .child(div().text_sm().text_color(palette.error).child(message))
                    .child(
                        Button::new("library-retry")
                            .label("Повторить")
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    ),
            );
        }

        header
            .child(
                h_flex()
                    .px_4()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("library-prev-page")
                            .label("‹")
                            .disabled(loading || !can_prev)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_page(false, cx);
                            })),
                    )
                    .child(div().text_sm().child(format!("Стр. {page} / {pages}")))
                    .child(
                        Button::new("library-next-page")
                            .label("›")
                            .disabled(loading || !can_next)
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
    use crate::api::ApiError;
    use crate::api::mock::{MockMangaApi, mock_galleries};
    use crate::api::models::Pagination;
    use std::sync::Arc;

    fn delegate() -> GalleryDelegate {
        GalleryDelegate::new(Arc::new(MockMangaApi::new()))
    }

    fn envelope(
        result: Vec<crate::api::models::GalleryListItem>,
    ) -> Pagination<crate::api::models::GalleryListItem> {
        Pagination {
            result,
            num_pages: Some(2),
            per_page: Some(25),
            total: Some(30),
        }
    }

    /// `apply_page` отражает загруженную страницу в состоянии делегата.
    #[test]
    fn apply_page_updates_state() {
        let mut delegate = delegate();
        let all = mock_galleries();
        delegate.apply_page(envelope(all.iter().take(25).cloned().collect()));
        assert_eq!(delegate.items().len(), 25);
        assert_eq!(delegate.pages_count(), 2);
        assert_eq!(delegate.total(), Some(30));
        assert_eq!(delegate.page(), 1);
        assert!(!delegate.loading());
        assert!(delegate.error().is_none());
    }

    /// Границы страниц: `can_next` / `can_prev` не выходят за пределы.
    #[test]
    fn page_bounds() {
        let mut delegate = delegate();
        // Без конверта известна только текущая страница.
        assert_eq!(delegate.pages_count(), 1);
        assert!(!delegate.can_prev());
        assert!(!delegate.can_next());

        let all = mock_galleries();
        delegate.apply_page(envelope(all.iter().take(25).cloned().collect()));
        assert!(delegate.can_next());
        assert!(!delegate.can_prev());

        delegate.page = 2;
        assert!(!delegate.can_next());
        assert!(delegate.can_prev());
    }

    /// `gallery_at` — индекс видимой строки текущей страницы.
    #[test]
    fn gallery_at_is_current_page() {
        let mut delegate = delegate();
        let all = mock_galleries();
        delegate.apply_page(envelope(all.iter().take(25).cloned().collect()));
        assert!(delegate.gallery_at(0).is_some());
        assert!(delegate.gallery_at(24).is_some());
        assert!(delegate.gallery_at(25).is_none());

        // Вторая страница — другие элементы.
        let first = delegate.gallery_at(0).expect("row 0").id;
        assert_eq!(first, 1);
    }

    /// 401/403 поднимает флаг «ключ отклонён» (ленивая валидация, этап 6);
    /// флаг забирается один раз; прочие ошибки его не поднимают.
    #[test]
    fn unauthorized_error_raises_key_rejected_flag() {
        let mut delegate = delegate();

        delegate.set_error(ApiError::Unauthorized("неверный ключ".into()));
        assert!(
            delegate.take_key_rejected(),
            "401/403 должен поднять флаг key_rejected"
        );
        assert!(
            !delegate.take_key_rejected(),
            "флаг забирается один раз (take)"
        );

        delegate.set_error(ApiError::Http {
            status: 500,
            message: "ошибка сервера".into(),
        });
        assert!(
            !delegate.take_key_rejected(),
            "прочие ошибки флаг не поднимают"
        );
    }
}
