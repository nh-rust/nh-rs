//! Экран Library (§3 `AGENTS.md`, этап 4): каталог и поиск галерей.
//!
//! Данные берутся из [`MangaApi`](crate::api::MangaApi): каталог
//! (`GET /galleries`) и поиск (`GET /search`) — серверная пагинация
//! (25 элементов на страницу; `/search` всегда отдаёт 25, §2.2). Поиск
//! дебаунсится (300 мс) и защищён счётчиком поколений: ответ на устаревший
//! запрос отбрасывается.
//!
//! Пресет фильтров (этап 7b, [`Filters`]): пока он ограничивает выборку
//! ограничивает выборку (язык или исключения), каталог переключается на
//! `/search` с компилированной строкой запроса; пользовательский поиск
//! дополняется фильтрами («на все действия»); сортировка из пресета
//! передаётся `/search` и `/galleries/tagged`. Смена пресета в настройках —
//! [`LibraryView::refresh_filters`].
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
use crate::settings::{Filters, Settings};
use crate::ui::saved::SavedMode;
use crate::ui::theme::current_palette;

/// Высота строки списка галерей (px). Все элементы должны быть одной высоты.
const ROW_HEIGHT: Pixels = px(56.);

/// Дебаунс поиска (мс): запрос отправляется после паузы в наборе текста.
const SEARCH_DEBOUNCE_MS: u64 = 300;

/// План следующего запроса делегата (этап 7b: фильтры-пресет).
///
/// Чистая функция от состояния делегата ([`GalleryDelegate::plan`]) —
/// юнит-тесты покрывают маршрутизацию без контекста GPUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RequestPlan {
    /// Режим «по тегу» с пустым запросом: `GET /galleries/tagged`.
    Tagged { tag_id: u64, sort: Option<String> },
    /// Поиск (`GET /search`): пользовательский запрос, компилированные
    /// фильтры или то и другое.
    Search { query: String, sort: Option<String> },
    /// Чистый каталог (фильтры не заданы): `GET /galleries`.
    Catalog,
}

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
    /// Текущий запрос поиска (пустой — каталог или режим тега).
    query: String,
    /// Режим «по тегу» (этап 7a): при пустом запросе список загружается
    /// через `GET /galleries/tagged` (`tag_id` этого тега). Непустой запрос
    /// поиска переключает список на `GET /search`; очистка поиска —
    /// возвращает список по тегу.
    tag: Option<Tag>,
    /// Пресет фильтров (этап 7b): язык, исключения, сортировка.
    filters: Filters,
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
            filters: Filters::default(),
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

    /// Активен ли пресет фильтров (этап 7b): язык или исключения заданы.
    pub fn filters_active(&self) -> bool {
        self.filters.is_active()
    }

    /// Текущий пресет фильтров (этап 7b).
    pub fn filters(&self) -> &Filters {
        &self.filters
    }

    /// Планирует следующий запрос с учётом режима (тег), пользовательского
    /// поиска и пресета фильтров (этап 7b):
    ///
    /// - непустой пользовательский запрос → `/search` (фильтры-пресет
    ///   добавляются к нему — «на все действия»);
    /// - режим тега с пустым запросом → `/galleries/tagged` (+ сортировка);
    /// - каталог с активными фильтрами → `/search` с компилированной
    ///   строкой (+ сортировка); иначе → `GET /galleries`.
    pub fn plan(&self) -> RequestPlan {
        let compiled = self.filters.compile();
        let sort = self.filters.sort_param();
        if !self.query.is_empty() {
            let query = match compiled {
                Some(filter_query) => format!("{filter_query} {}", self.query),
                None => self.query.clone(),
            };
            return RequestPlan::Search { query, sort };
        }
        if let Some(tag) = self.tag.as_ref() {
            return RequestPlan::Tagged {
                tag_id: tag.id,
                sort,
            };
        }
        match compiled {
            Some(query) => RequestPlan::Search { query, sort },
            None => RequestPlan::Catalog,
        }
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
        let debounce = !self.query.is_empty();
        let plan = self.plan();
        let page = self.page;

        cx.spawn(
            async move |this: WeakEntity<ListState<Self>>, cx: &mut AsyncApp| {
                if debounce {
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
                let result = match plan {
                    // Режим «по тегу» (этап 7a) + сортировка из пресета (7b).
                    RequestPlan::Tagged { tag_id, sort } => {
                        api.tagged_galleries(tag_id, page, None, sort.as_deref())
                            .await
                    }
                    RequestPlan::Search { query, sort } => {
                        api.search(&query, page, sort.as_deref()).await
                    }
                    RequestPlan::Catalog => api.list_galleries(page, None).await,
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
/// `GET /galleries/tagged`). При активном пресете фильтров (этап 7b)
/// каталог переключается на `/search` с компилированной строкой запроса.
pub struct LibraryView {
    list: Entity<ListState<GalleryDelegate>>,
    /// Запрошено открытие настроек (AppView забирает через
    /// `take_settings_request`).
    settings_requested: bool,
    /// Запрошено открытие экрана «Теги» (AppView забирает через
    /// `take_tags_request`, этап 7a).
    tags_requested: bool,
    /// Запрошено открытие экрана «Избранное» / «История» (AppView забирает
    /// через `take_saved_request`, этап 8a).
    saved_requested: Option<SavedMode>,
}

impl LibraryView {
    /// Создаёт экран каталога и запускает загрузку первой страницы.
    ///
    /// Поле поиска живёт внутри `ListState` (создаётся в конструкторе
    /// списка, ему нужен `&mut Window` — поэтому конструктор экрана
    /// принимает окно). Пресет фильтров (этап 7b) читается из
    /// `settings.toml`; смена — [`refresh_filters`](Self::refresh_filters).
    pub fn new(window: &mut Window, cx: &mut Context<Self>, api: ApiHandle) -> Self {
        let mut delegate = GalleryDelegate::new(api);
        delegate.filters = Settings::load().filters;
        Self::build(delegate, window, cx)
    }

    /// Создаёт экран в режиме «по тегу» (этап 7a): список галерей с тегом
    /// загружается через `GET /galleries/tagged`; поиск в поле списка
    /// переключает экран на `GET /search`, очистка поиска — возвращает
    /// список по тегу.
    pub fn tagged(window: &mut Window, cx: &mut Context<Self>, api: ApiHandle, tag: Tag) -> Self {
        let mut delegate = GalleryDelegate::new(api);
        delegate.tag = Some(tag);
        delegate.filters = Settings::load().filters;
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
            saved_requested: None,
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

    /// Забирает запрос открытия экрана «Избранное» / «История» (AppView,
    /// этап 8a).
    pub fn take_saved_request(&mut self) -> Option<SavedMode> {
        std::mem::take(&mut self.saved_requested)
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

    /// Применяет новый пресет фильтров (этап 7b): перезагружает текущий
    /// список (каталог / тег / поиск) с первой страницы. Вызывается
    /// AppView после сохранения фильтров в `settings.toml`.
    pub fn refresh_filters(&self, filters: Filters, cx: &mut Context<Self>) {
        self.list
            .update(cx, |list, cx| {
                let delegate = list.delegate_mut();
                delegate.filters = filters;
                delegate.page = 1;
                delegate.fetch(cx)
            })
            .detach();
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
            // Заголовок: поиск перекрывает режим тега (этап 7a); активный
            // пресет фильтров помечает каталог (этап 7b).
            let title = if !delegate.query().is_empty() {
                "Поиск".to_string()
            } else if let Some(tag) = delegate.tag() {
                format!("Тег: {}", tag.name)
            } else if delegate.filters_active() {
                "Каталог · фильтры".to_string()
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
                        // Избранное (этап 8a): локальные закладки.
                        Button::new("library-saved-bookmarks")
                            .label("Избранное")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.saved_requested = Some(SavedMode::Bookmarks);
                                cx.notify();
                            })),
                    )
                    .child(
                        // История чтения (этап 8a): локальный журнал просмотров.
                        Button::new("library-saved-history")
                            .label("История")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.saved_requested = Some(SavedMode::History);
                                cx.notify();
                            })),
                    )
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
    use super::{GalleryDelegate, RequestPlan};
    use crate::api::ApiError;
    use crate::api::mock::{MockMangaApi, mock_galleries};
    use crate::api::models::{Pagination, Tag};
    use crate::settings::Filters;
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

    /// Маршрутизация запросов (этап 7b): без фильтров каталог идёт на
    /// `GET /galleries`.
    #[test]
    fn plan_catalog_without_filters() {
        let delegate = delegate();
        assert_eq!(delegate.plan(), RequestPlan::Catalog);
        assert!(!delegate.filters_active());
    }

    /// Активный пресет фильтров переключает каталог на `/search` с
    /// компилированной строкой; сортировка передаётся параметром.
    #[test]
    fn plan_search_when_filters_active() {
        let mut delegate = delegate();
        delegate.filters = Filters {
            language: Some("english".into()),
            exclude_tags: vec!["tag-1".into()],
            sort: Some("popular".into()),
        };
        assert!(delegate.filters_active());
        assert_eq!(
            delegate.plan(),
            RequestPlan::Search {
                query: "language:english -tag:tag-1".into(),
                sort: Some("popular".into()),
            }
        );
    }

    /// Режим «по тегу» с пустым запросом → `/galleries/tagged` + сортировка
    /// из пресета; пользовательский поиск перекрывает режим тега.
    #[test]
    fn plan_tagged_mode_and_search_override() {
        let mut delegate = delegate();
        delegate.tag = Some(Tag {
            id: 42,
            tag_type: "tag".into(),
            name: "fixture".into(),
            slug: "fixture".into(),
            url: String::new(),
            count: 1,
            description: None,
        });
        delegate.filters = Filters {
            sort: Some("date".into()),
            ..Default::default()
        };
        assert_eq!(
            delegate.plan(),
            RequestPlan::Tagged {
                tag_id: 42,
                sort: Some("date".into()),
            }
        );

        // Пользовательский запрос перекрывает режим тега.
        delegate.query = "fixture search".into();
        assert_eq!(
            delegate.plan(),
            RequestPlan::Search {
                query: "fixture search".into(),
                sort: Some("date".into()),
            }
        );
    }

    /// «На все действия»: активный пресет добавляется к пользовательскому
    /// запросу поиска.
    #[test]
    fn plan_appends_filters_to_user_query() {
        let mut delegate = delegate();
        delegate.query = "some words".into();
        delegate.filters = Filters {
            language: Some("japanese".into()),
            ..Default::default()
        };
        assert_eq!(
            delegate.plan(),
            RequestPlan::Search {
                query: "language:japanese some words".into(),
                sort: None,
            }
        );
    }
}
