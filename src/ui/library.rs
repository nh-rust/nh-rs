//! Каталог, поиск и подборка «Популярно сейчас».
//!
//! Данные берутся из [`MangaApi`](crate::api::MangaApi): каталог
//! (`GET /galleries`) и поиск (`GET /search`) — серверная пагинация
//! (25 элементов на страницу; `/search` всегда отдаёт 25, §2.2). Поиск
//! дебаунсится (1 с) и защищён счётчиком поколений: ответ на устаревший
//! запрос отбрасывается.
//!
//! Пресет [`Filters`] переключает каталог на `/search`, когда задан язык,
//! исключения или условие по числу страниц. Сортировка передаётся `/search`
//! и `/galleries/tagged`. В подборке фильтры применяются локально, в порядке
//! `/galleries/popular` и без пагинации. Смена пресета в настройках —
//! [`LibraryView::refresh_filters`].
//!
//! Поле поиска над сеткой запускает загрузку через API. Сетка показывает
//! до 25 галерей в адаптивных колонках; клик по карточке открывает Details.
//! Пагинация и повтор запроса находятся в шапке экрана.
//!
use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use std::{rc::Rc, time::Duration};

use super::followed::FollowStatus;

use crate::ui::scale::scaled_px;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{h_flex, v_flex};

use crate::api::models::{GalleryListItem, Pagination, Tag};
use crate::api::{ApiError, ApiHandle, TagType};
use crate::images::ImageLoaderHandle;
use crate::settings::{Filters, Settings};
use crate::store;
use crate::ui::input as input_behavior;
use crate::ui::previews::Previews;
use crate::ui::shelf::{self, icon};
use crate::ui::theme::current_palette;
use gpui_component::tooltip::Tooltip;
use gpui_component::{IconName, Sizable};
use std::collections::HashSet;

use super::artists::ArtistLookup;
use super::catalog_tags::{self, TagCache};

const CATALOG_COLUMNS: usize = 5;
const CATALOG_PAGE_SIZE: u32 = 25;

/// Дебаунс поиска (мс): запрос отправляется после паузы в наборе текста.
const SEARCH_DEBOUNCE: Duration = Duration::from_secs(1);

/// Валидный номер страницы для явного перехода; некорректный ввод и текущая
/// страница не запускают новый запрос.
fn requested_page(value: &str, current: u32, pages: u32, loading: bool) -> Option<u32> {
    let requested = value.trim().parse::<u32>().ok()?;
    (!loading && requested > 0 && requested <= pages && requested != current).then_some(requested)
}

/// Требуется ли синхронизировать поле с каталогом. При той же странице
/// сохраняем пользовательский черновик между кадрами.
fn page_input_needs_sync(last_synced_page: u32, page: u32) -> bool {
    last_synced_page != page
}

/// План следующего запроса делегата (этап 7b: фильтры-пресет).
///
/// Чистая функция от состояния делегата ([`GalleryDelegate::plan`]) —
/// юнит-тесты покрывают маршрутизацию без контекста GPUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RequestPlan {
    /// Подборка в порядке сервиса: `GET /galleries/popular`.
    Popular,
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
/// Делегат хранит только текущую страницу; поиск и пагинация
/// выполняются через [`MangaApi`](crate::api::MangaApi).
pub struct GalleryDelegate {
    api: ApiHandle,
    previews: Option<Previews>,
    /// Элементы текущей страницы каталога.
    items: Vec<GalleryListItem>,
    tags: TagCache,
    artist_lookup: ArtistLookup,
    popular: bool,
    tags_loading: bool,
    /// Текущий запрос поиска (пустой — каталог или режим тега).
    query: String,
    /// Точный тег для подписки из самостоятельного поиска `group:…`.
    searched_group: Option<Tag>,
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
    waiting_for_input_pause: bool,
    /// Идёт запрос (пагинация блокируется, показывается состояние загрузки).
    loading: bool,
    /// Ошибка последнего запроса (для шапки экрана).
    error: Option<ApiError>,
    /// Сервер отклонил ключ (401/403): ленивая валидация (§6, этап 6).
    /// AppView забирает флаг через [`take_key_rejected`](Self::take_key_rejected)
    /// и возвращает пользователя на Onboarding.
    key_rejected: bool,
}

impl RequestPlan {
    /// Одна и та же выборка в каталоге и при проверке подписок.
    pub(super) fn for_tag(tag: &Tag, filters: &Filters) -> Self {
        let sort = filters.sort_param();
        if let Some(query) = filters.compile() {
            let name = tag.name.replace('"', "");
            Self::Search {
                query: format!(r#"{}:"{name}" {query}"#, tag.tag_type),
                sort,
            }
        } else {
            Self::Tagged {
                tag_id: tag.id,
                sort,
            }
        }
    }
    pub(super) fn request(
        &self,
        api: &ApiHandle,
        page: u32,
        size: u32,
    ) -> crate::api::GalleryListFuture {
        match self {
            Self::Popular => api.popular(),
            Self::Tagged { tag_id, sort } => {
                api.tagged_galleries(*tag_id, page, Some(size), sort.as_deref())
            }
            Self::Search { query, sort } => api.search(query, page, sort.as_deref()),
            Self::Catalog => api.list_galleries(page, Some(size)),
        }
    }
}

impl GalleryDelegate {
    /// Создаёт делегат для указанного API.
    pub fn new(api: ApiHandle) -> Self {
        Self {
            api,
            previews: None,
            items: Vec::new(),
            tags: TagCache::default(),
            artist_lookup: ArtistLookup::default(),
            popular: false,
            tags_loading: false,
            query: String::new(),
            searched_group: None,
            tag: None,
            filters: Filters::default(),
            page: 1,
            num_pages: None,
            total: None,
            generation: 0,
            waiting_for_input_pause: false,
            loading: false,
            error: None,
            key_rejected: false,
        }
    }

    fn missing_tag_ids(&self) -> Vec<u64> {
        self.tags.missing(
            self.items
                .iter()
                .filter(|item| self.artist_lookup.get(item.id).is_none())
                .flat_map(|item| item.tag_ids.iter().copied()),
        )
    }

    fn artists(&self, item: &GalleryListItem) -> Vec<Tag> {
        self.gallery_tags(item)
            .into_iter()
            .filter(Tag::is_artist)
            .collect()
    }

    fn gallery_tags(&self, item: &GalleryListItem) -> Vec<Tag> {
        self.artist_lookup
            .get(item.id)
            .map_or_else(|| self.tags.tags(&item.tag_ids), |tags| tags.to_vec())
    }

    fn visible_items(&self) -> impl Iterator<Item = &GalleryListItem> {
        let filters = &self.filters;
        let has_tag_filters = self.has_tag_filters();
        self.items.iter().filter(move |item| {
            !self.popular
                || (catalog_tags::matches_pages(filters, item.num_pages)
                    && (!has_tag_filters
                        || catalog_tags::matches_tags(
                            filters,
                            &self.gallery_tags(item),
                            self.tags_complete(item),
                        )))
        })
    }

    fn has_tag_filters(&self) -> bool {
        self.filters
            .language
            .as_deref()
            .is_some_and(|language| !language.trim().is_empty())
            || self
                .filters
                .exclude_tags
                .iter()
                .any(|slug| !slug.trim().is_empty())
    }

    fn followable_tag(&self) -> Option<&Tag> {
        self.displayed_tag().filter(|tag| {
            matches!(tag.tag_type.as_str(), "artist" | "group") && !tag.name.trim().is_empty()
        })
    }

    fn displayed_tag(&self) -> Option<&Tag> {
        if self.query.is_empty() {
            self.tag()
        } else {
            self.searched_group.as_ref()
        }
    }

    fn tags_complete(&self, item: &GalleryListItem) -> bool {
        self.artist_lookup.get(item.id).is_some()
            || (!item.tag_ids.is_empty() && self.tags.complete(&item.tag_ids))
    }

    fn galleries_missing_artists(&self) -> Vec<u64> {
        self.items
            .iter()
            .filter(|item| self.artist_lookup.get(item.id).is_none())
            .filter(|item| !self.tags_complete(item) || self.artists(item).is_empty())
            .map(|item| item.id)
            .collect()
    }

    fn remember_tags(&mut self, tags: Vec<Tag>) {
        self.tags.remember(&[], tags);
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
        if self.popular {
            return RequestPlan::Popular;
        }
        let compiled = self.filters.compile();
        let sort = self.filters.sort_param();
        if !self.query.is_empty() {
            let query = match compiled {
                Some(filter_query) => format!("{filter_query} {}", self.query),
                None => self.query.clone(),
            };
            return RequestPlan::Search { query, sort };
        }
        if let Some(tag) = &self.tag {
            return RequestPlan::for_tag(tag, &self.filters);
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
        self.num_pages = page.num_pages.filter(|_| !self.popular);
        self.total = page.total.filter(|_| !self.popular);
        self.loading = false;
        self.error = None;
    }

    /// Фиксирует ошибку последнего запроса.
    ///
    /// В каталоге 401/403 поднимает флаг [`key_rejected`](Self::key_rejected)
    /// для ленивой проверки ключа. Подборка отправляется без ключа и показывает
    /// ошибку на месте.
    pub fn set_error(&mut self, error: ApiError) {
        self.loading = false;
        if !self.popular && matches!(error, ApiError::Unauthorized(_)) {
            self.key_rejected = true;
        }
        self.error = Some(error);
    }

    /// Забирает флаг «ключ отклонён сервисом» (AppView).
    pub fn take_key_rejected(&mut self) -> bool {
        std::mem::take(&mut self.key_rejected)
    }

    fn retry_artists(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let api = self.api.clone();
        let ids = self.missing_tag_ids();
        let generation = self.generation;
        self.artist_lookup.clear_error();
        self.tags_loading = !ids.is_empty();
        cx.notify();
        cx.spawn(async move |this, cx| {
            Self::fetch_artists(ids, &api, &this, generation, cx).await;
            Self::finish_tag_loading(&this, generation, cx);
        })
    }

    fn finish_tag_loading(this: &WeakEntity<Self>, generation: u64, cx: &mut AsyncApp) {
        let _ = this.update(cx, |delegate, cx| {
            if delegate.generation == generation {
                delegate.tags_loading = false;
                cx.notify();
            }
        });
    }

    async fn fetch_artists(
        ids: Vec<u64>,
        api: &ApiHandle,
        this: &WeakEntity<Self>,
        generation: u64,
        cx: &mut AsyncApp,
    ) {
        let Ok(Some((delay, popular))) = this.read_with(cx, |delegate, _| {
            (delegate.generation == generation)
                .then(|| (delegate.artist_lookup.retry_delay(), delegate.popular))
        }) else {
            return;
        };
        if !delay.is_zero() {
            cx.background_executor().timer(delay).await;
        }
        // Сетка уже доступна. Ошибка отдельного пакета не скрывает выдачу.
        for batch in ids.chunks(100) {
            let tags = match ArtistLookup::with_retry(
                async || api.tags_by_ids(batch).await,
                cx.background_executor(),
            )
            .await
            {
                Ok(tags) => tags,
                Err(error)
                    if popular
                        || matches!(
                            error,
                            ApiError::RateLimited { .. }
                                | ApiError::Network(_)
                                | ApiError::Connection(_)
                                | ApiError::ProxyAuth
                        ) =>
                {
                    let _ = this.update(cx, |delegate, cx| {
                        if delegate.generation == generation {
                            delegate.artist_lookup.set_error(error);
                            cx.notify();
                        }
                    });
                    return;
                }
                Err(_) => continue,
            };
            if !this
                .update(cx, |delegate, cx| {
                    if delegate.generation != generation {
                        return false;
                    }
                    delegate.tags.remember(batch, tags);
                    cx.notify();
                    true
                })
                .unwrap_or(false)
            {
                return;
            }
        }
        if !popular
            && let Ok(Some(ids)) = this.read_with(cx, |delegate, _| {
                (delegate.generation == generation).then(|| delegate.galleries_missing_artists())
            })
        {
            ArtistLookup::fetch(ids, api, this, |delegate| &mut delegate.artist_lookup, cx).await;
        }
    }

    /// Запускает загрузку текущего запроса и страницы (поиск или пагинация).
    ///
    /// Увеличивает поколение: ответы на устаревшие запросы отбрасываются.
    /// Ввод дебаунсится на 1 с; явные действия запускаются сразу. Экран владеет задачей
    /// и отменяет её при следующем запросе.
    pub fn fetch(&mut self, debounce: bool, cx: &mut Context<Self>) -> Task<()> {
        self.generation += 1;
        let request_gen = self.generation;
        self.loading = true;
        self.tags_loading = false;
        self.waiting_for_input_pause = debounce;
        self.error = None;
        self.artist_lookup.clear_error();
        if let Some(previews) = &self.previews {
            previews.clear(cx);
        }
        cx.notify();

        let api = self.api.clone();
        let plan = self.plan();
        let page = self.page;
        let group_name = if self.searched_group.is_none() {
            exact_group_name(&self.query).map(str::to_lowercase)
        } else {
            None
        };

        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if debounce {
                // Дебаунс: ждём паузу в наборе, чтобы не дёргать API на
                // каждый символ.
                cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            }
            // Если уже выдан новый запрос — ответ не нужен.
            let stale = this
                .update(cx, |delegate, _| {
                    if delegate.generation != request_gen {
                        return true;
                    }
                    delegate.waiting_for_input_pause = false;
                    false
                })
                .unwrap_or(true);
            if stale {
                return;
            }
            let result = plan.request(&api, page, CATALOG_PAGE_SIZE).await;
            match result {
                Ok(page) => {
                    let Ok(Some(ids)) = this.update(cx, |delegate, cx| {
                        if delegate.generation != request_gen {
                            return None;
                        }
                        delegate.apply_page(page);
                        let ids = delegate.missing_tag_ids();
                        delegate.tags_loading = !ids.is_empty();
                        cx.notify();
                        Some(ids)
                    }) else {
                        return;
                    };
                    if let Some(name) = group_name
                        && let Ok(matches) = api.search_tags(TagType::Group, &name).await
                        && let Some(tag) = matches
                            .result
                            .into_iter()
                            .find(|tag| tag.tag_type == "group" && tag.name.to_lowercase() == name)
                    {
                        let _ = this.update(cx, |delegate, cx| {
                            if delegate.generation == request_gen {
                                delegate.searched_group = Some(tag);
                                cx.notify();
                            }
                        });
                    }
                    Self::fetch_artists(ids, &api, &this, request_gen, cx).await;
                    Self::finish_tag_loading(&this, request_gen, cx);
                }
                Err(err) => {
                    this.update(cx, |delegate, cx| {
                        if delegate.generation == request_gen {
                            delegate.set_error(err);
                        }
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
    }
}

/// Подписка относится к целой группе, поэтому принимаем только одиночный селектор.
fn exact_group_name(query: &str) -> Option<&str> {
    let name = query.strip_prefix("group:")?.trim();
    if let Some(quoted) = name.strip_prefix('"') {
        let name = quoted.strip_suffix('"')?.trim();
        return (!name.is_empty() && !name.contains('"')).then_some(name);
    }
    (!name.is_empty() && !name.contains(char::is_whitespace) && !name.contains('"')).then_some(name)
}

/// Экран Library: список галерей с поиском и пагинацией.
///
/// Открытие карточки передаёт ID галереи в AppView для перехода в Details.
///
/// Режимы списка: каталог (`GET /galleries`, по умолчанию), поиск
/// (`GET /search`) и «по тегу» ([`tagged`](Self::tagged), этап 7a:
/// `GET /galleries/tagged`). При активном пресете фильтров (этап 7b)
/// каталог переключается на `/search` с компилированной строкой запроса.
pub struct LibraryView {
    catalog: Entity<GalleryDelegate>,
    search_input: Entity<InputState>,
    page_input: Entity<InputState>,
    /// Последняя страница, записанная в поле. Не перезаписываем черновик
    /// пользователя при обычной перерисовке экрана.
    page_input_page: u32,
    request_task: Task<()>,
    grid_scroll: ScrollHandle,
    open_gallery: Option<u64>,
    tag_clicked: Option<Tag>,
    follow_request: Option<Tag>,
    followed: HashSet<u64>,
    follow_busy: bool,
    follow_status: Option<Rc<FollowStatus>>,
    back: bool,
    can_go_back: bool,
    subscription: Option<u64>,
    acknowledged: bool,
    bookmarks: HashSet<u64>,
    bookmark_error: bool,
    dense: bool,
    order: PageOrder,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum PageOrder {
    #[default]
    Server,
    Title,
    Length,
}
impl PageOrder {
    fn label(self) -> &'static str {
        tr_static(match self {
            Self::Server => "По умолчанию",
            Self::Title => "По названию",
            Self::Length => "По объёму",
        })
    }
    fn next(self) -> Self {
        match self {
            Self::Server => Self::Title,
            Self::Title => Self::Length,
            Self::Length => Self::Server,
        }
    }
}

impl LibraryView {
    pub(crate) fn window_title(&self, cx: &App) -> String {
        let delegate = self.catalog.read(cx);
        if delegate.popular {
            tr("Популярно сейчас")
        } else if let Some(tag) = delegate.displayed_tag() {
            tr_format!("Тег: {}", "Tag: {}", tag.name)
        } else if !delegate.query().is_empty() {
            tr("Поиск")
        } else {
            tr("Каталог")
        }
    }

    /// Создаёт экран каталога и запускает загрузку первой страницы.
    ///
    /// Полю поиска нужен `&mut Window`. Пресет фильтров (этап 7b) читается из
    /// `settings.toml`; смена — [`refresh_filters`](Self::refresh_filters).
    ///
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        api: ApiHandle,
        loader: ImageLoaderHandle,
    ) -> Self {
        let mut delegate = GalleryDelegate::new(api);
        delegate.filters = Settings::load().filters;
        Self::build(delegate, window, cx, loader)
    }

    /// Создаёт отдельную подборку «Популярно сейчас».
    pub(crate) fn popular(
        window: &mut Window,
        cx: &mut Context<Self>,
        api: ApiHandle,
        loader: ImageLoaderHandle,
    ) -> Self {
        let mut delegate = GalleryDelegate::new(api);
        delegate.popular = true;
        delegate.filters = Settings::load().filters;
        Self::build(delegate, window, cx, loader)
    }

    pub(crate) fn is_popular(&self, cx: &App) -> bool {
        self.catalog.read(cx).popular
    }

    /// Создаёт экран в режиме «по тегу» (этап 7a): список галерей с тегом
    /// загружается через `GET /galleries/tagged`; поиск в поле списка
    /// переключает экран на `GET /search`, очистка поиска — возвращает
    /// список по тегу.
    pub fn tagged(
        window: &mut Window,
        cx: &mut Context<Self>,
        api: ApiHandle,
        loader: ImageLoaderHandle,
        tag: Tag,
        subscription: Option<Filters>,
    ) -> Self {
        let mut delegate = GalleryDelegate::new(api);
        let id = subscription.as_ref().map(|_| tag.id);
        delegate.tag = Some(tag);
        delegate.filters = subscription.unwrap_or_else(|| Settings::load().filters);
        let mut view = Self::build(delegate, window, cx, loader);
        view.subscription = id;
        view
    }

    /// Общая сборка экрана: список + первичная загрузка.
    fn build(
        delegate: GalleryDelegate,
        window: &mut Window,
        cx: &mut Context<Self>,
        loader: ImageLoaderHandle,
    ) -> Self {
        let catalog = cx.new(|cx| {
            let mut delegate = delegate;
            delegate.previews = Some(Previews::new(loader.clone(), cx));
            delegate
        });
        let search_input = cx.new(|cx| InputState::new(window, cx));
        let page_input = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&page_input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.submit_page(cx);
                // После подтверждения поле больше не остаётся сфокусированным:
                // рамка и мигающий курсор должны показываться только во время
                // ввода номера страницы.
                window.blur(cx);
            }
        })
        .detach();
        cx.subscribe_in(
            &search_input,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::Change => this.submit_search(false, cx),
                InputEvent::PressEnter { .. } => {
                    this.submit_search(true, cx);
                    window.blur(cx);
                }
                _ => {}
            },
        )
        .detach();
        cx.observe(&catalog, |_, _, cx| cx.notify()).detach();
        let request_task = catalog.update(cx, |delegate, cx| delegate.fetch(false, cx));
        Self {
            catalog,
            search_input,
            page_input,
            page_input_page: 0,
            request_task,
            grid_scroll: ScrollHandle::new(),
            open_gallery: None,
            tag_clicked: None,
            follow_request: None,
            followed: HashSet::new(),
            follow_busy: false,
            follow_status: None,
            back: false,
            can_go_back: false,
            subscription: None,
            acknowledged: false,
            bookmarks: Self::bookmark_ids(),
            bookmark_error: false,
            dense: Settings::load().catalog_dense,
            order: PageOrder::default(),
        }
    }

    pub(crate) fn set_back_enabled(&mut self, enabled: bool) {
        self.can_go_back = enabled;
    }
    pub(crate) fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }
    /// Не снимаем отметку при ошибке загрузки или переходе в поиск.
    pub(crate) fn take_loaded_subscription(&mut self, cx: &App) -> Option<u64> {
        let id = self.subscription?;
        let d = self.catalog.read(cx);
        if self.acknowledged || d.loading || d.error.is_some() || !d.query.is_empty() {
            return None;
        }
        self.acknowledged = true;
        Some(id)
    }

    fn submit_search(&mut self, explicit: bool, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().trim().to_owned();
        let task = self.catalog.update(cx, |delegate, cx| {
            if delegate.query == query
                && (!explicit || (delegate.loading && !delegate.waiting_for_input_pause))
            {
                return None;
            }
            if delegate.query != query {
                delegate.searched_group = None;
                delegate.query = query;
            }
            delegate.page = 1;
            delegate.items.clear();
            delegate.num_pages = None;
            delegate.total = None;
            Some(delegate.fetch(!explicit, cx))
        });
        if let Some(task) = task {
            self.request_task = task;
            self.grid_scroll.set_offset(point(px(0.), px(0.)));
        }
    }

    /// Забирает ID открываемой галереи.
    pub fn take_open_gallery(&mut self) -> Option<u64> {
        self.open_gallery.take()
    }

    /// Забирает выбранного автора для перехода в каталог.
    pub(crate) fn take_tag_clicked(&mut self) -> Option<Tag> {
        self.tag_clicked.take()
    }

    pub(crate) fn remember_details_tags(
        &mut self,
        id: u64,
        tags: Vec<Tag>,
        cx: &mut Context<Self>,
    ) {
        self.catalog.update(cx, |delegate, cx| {
            if delegate.items.iter().any(|item| item.id == id)
                && delegate.artist_lookup.remember(id, tags)
            {
                cx.notify();
            }
        });
    }

    pub(crate) fn take_follow_request(&mut self) -> Option<Tag> {
        self.follow_request.take()
    }

    pub(crate) fn sync_followed(
        &mut self,
        busy: bool,
        status: Option<Rc<FollowStatus>>,
        cx: &mut Context<Self>,
    ) {
        self.followed = store::load_followed()
            .into_iter()
            .map(|entry| entry.tag_id)
            .collect();
        self.follow_busy = busy;
        self.follow_status = status;
        cx.notify();
    }

    /// Забирает флаг ошибки авторизации в каталоге.
    pub fn take_key_rejected(&self, cx: &mut Context<Self>) -> bool {
        self.catalog
            .update(cx, |delegate, _| delegate.take_key_rejected())
    }

    fn bookmark_ids() -> HashSet<u64> {
        store::load_bookmarks().into_iter().map(|b| b.id).collect()
    }

    /// Синхронизирует сердечки после правки в другом разделе.
    pub(crate) fn sync_bookmarks(&mut self, cx: &mut Context<Self>) {
        self.bookmarks = Self::bookmark_ids();
        cx.notify();
    }

    fn toggle_bookmark(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(item) = self.catalog.read(cx).items().iter().find(|i| i.id == id) else {
            return;
        };
        let delegate = self.catalog.read(cx);
        let result = store::toggle_bookmark(
            id,
            item.display_title(),
            item.num_pages,
            item.thumbnail.as_deref(),
            delegate.gallery_tags(item),
            delegate.tags_complete(item),
        );
        self.bookmark_error = result.is_err();
        match result {
            Ok(true) => {
                self.bookmarks.insert(id);
            }
            Ok(false) => {
                self.bookmarks.remove(&id);
            }
            Err(err) => tracing::warn!(%err,"не удалось изменить закладки"),
        }
        cx.notify();
    }

    /// Переключает страницу каталога и возвращает прокрутку наверх.
    fn change_page(&mut self, next: bool, cx: &mut Context<Self>) {
        let task = self.catalog.update(cx, |delegate, cx| {
            if delegate.loading {
                return None;
            }
            match next {
                true if delegate.can_next() => delegate.page += 1,
                false if delegate.can_prev() => delegate.page -= 1,
                _ => return None,
            }
            Some(delegate.fetch(false, cx))
        });
        if let Some(task) = task {
            self.request_task = task;
            self.grid_scroll.set_offset(point(px(0.), px(0.)));
        }
    }

    fn submit_page(&mut self, cx: &mut Context<Self>) {
        let value = self.page_input.read(cx).value();
        let task = self.catalog.update(cx, |delegate, cx| {
            let requested = requested_page(
                &value,
                delegate.page,
                delegate.pages_count(),
                delegate.loading,
            )?;
            delegate.page = requested;
            Some(delegate.fetch(false, cx))
        });
        if let Some(task) = task {
            self.request_task = task;
            self.grid_scroll.set_offset(point(px(0.), px(0.)));
        }
    }

    fn sync_page_input(&mut self, window: &mut Window, cx: &mut Context<Self>, page: u32) {
        if !page_input_needs_sync(self.page_input_page, page) {
            return;
        }
        let value = page.to_string();
        if self.page_input.read(cx).value() != value {
            self.page_input
                .update(cx, |input, cx| input.set_value(value, window, cx));
        }
        self.page_input_page = page;
    }

    /// Повторяет последний запрос после ошибки.
    fn retry(&mut self, cx: &mut Context<Self>) {
        self.request_task = self
            .catalog
            .update(cx, |delegate, cx| delegate.fetch(false, cx));
    }

    /// Применяет сохранённый пресет и загружает первую страницу каталога.
    pub(crate) fn restore_filters(&mut self, cx: &mut Context<Self>) {
        let settings = Settings::load();
        self.dense = settings.catalog_dense;
        let current = settings.filters;
        if self.catalog.read(cx).filters != current {
            self.refresh_filters(current, cx);
        }
    }
    pub fn refresh_filters(&mut self, filters: Filters, cx: &mut Context<Self>) {
        if self.subscription.is_some() {
            return;
        }
        self.request_task = self.catalog.update(cx, |delegate, cx| {
            delegate.filters = filters;
            delegate.page = 1;
            delegate.fetch(false, cx)
        });
        self.grid_scroll.set_offset(point(px(0.), px(0.)));
    }

    fn render_grid(&self, width: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let grid_padding = scaled_px(24., cx);
        let grid_gap = scaled_px(18., cx);
        let target_width = scaled_px(if self.dense { 100. } else { 150. }, cx);
        let (columns, card_width) = shelf::grid_geometry(
            width - grid_padding * 2.,
            grid_gap,
            target_width,
            if self.dense { 7 } else { CATALOG_COLUMNS },
        );
        let cover_height = (card_width * 1.4).clamp(scaled_px(72., cx), scaled_px(380., cx));
        let mut cards = {
            let catalog = self.catalog.read(cx);
            let previews = catalog
                .previews
                .as_ref()
                .expect("catalog previews initialized");
            catalog
                .visible_items()
                .map(|item| {
                    (
                        item.id,
                        item.display_title().to_owned(),
                        item.num_pages,
                        catalog.artists(item),
                        previews.render(item.thumbnail.as_deref(), card_width, cover_height, cx),
                    )
                })
                .collect::<Vec<_>>()
        };
        match self.order {
            PageOrder::Title => cards.sort_by_cached_key(|card| card.1.to_lowercase()),
            PageOrder::Length => cards.sort_by_key(|card| card.2),
            PageOrder::Server => {}
        }
        let mut cards = cards.into_iter();
        let rows = std::iter::from_fn(|| {
            let row = cards.by_ref().take(columns).collect::<Vec<_>>();
            (!row.is_empty()).then_some(row)
        })
        .map(|items| {
            h_flex()
                .items_start()
                .gap(grid_gap)
                .children(
                    items
                        .into_iter()
                        .map(|(id, title, num_pages, artists, preview)| {
                            let saved = self.bookmarks.contains(&id);
                            let label = tr_static(if saved {
                                "Убрать из избранного"
                            } else {
                                "В закладки"
                            });
                            let heart = h_flex()
                                .id(("catalog-favorite", id))
                                .absolute()
                                .top_2()
                                .right_2()
                                .size(rems(1.875))
                                .justify_center()
                                .rounded_full()
                                .bg(palette.surface)
                                .text_color(if saved {
                                    palette.accent
                                } else {
                                    palette.text_secondary
                                })
                                .role(Role::Button)
                                .aria_label(label)
                                .tab_index(0)
                                .cursor_pointer()
                                .hover(|e| e.bg(palette.elevated).text_color(palette.accent_hover))
                                .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
                                .child(
                                    icon(if saved { shelf::FILLED } else { shelf::HEART }, cx)
                                        .with_size(scaled_px(16., cx)),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_bookmark(id, cx)
                                }))
                                .on_key_down(cx.listener(
                                    move |this, event: &KeyDownEvent, _, cx| {
                                        if matches!(event.keystroke.key.as_str(), "enter" | "space")
                                        {
                                            cx.stop_propagation();
                                            this.toggle_bookmark(id, cx)
                                        }
                                    },
                                ));
                            div()
                                .relative()
                                .id(("catalog-gallery", id))
                                .w(card_width)
                                .flex_shrink_0()
                                .rounded_md()
                                .overflow_hidden()
                                .hover(|card| card.text_color(palette.accent_hover))
                                .cursor_pointer()
                                .role(Role::Button)
                                .aria_label(tr_format!(
                                    "{title} — {num_pages} страниц",
                                    "{title} — Pages: {num_pages}"
                                ))
                                .tab_index(0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_gallery = Some(id);
                                    cx.notify();
                                }))
                                .on_key_down(cx.listener(
                                    move |this, event: &KeyDownEvent, _, cx| {
                                        if matches!(event.keystroke.key.as_str(), "enter" | "space")
                                        {
                                            this.open_gallery = Some(id);
                                            cx.notify();
                                        }
                                    },
                                ))
                                .child(preview.rounded_lg())
                                .child(heart)
                                .child(
                                    v_flex()
                                        .pt_2()
                                        .gap_1()
                                        .text_sm()
                                        .child(
                                            super::components::gallery_title(title)
                                                .font_weight(FontWeight::SEMIBOLD),
                                        )
                                        .when(!artists.is_empty(), |row| {
                                            row.child(super::artists::links(
                                                artists,
                                                false,
                                                |view, tag| view.tag_clicked = Some(tag),
                                                cx,
                                            ))
                                        })
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(palette.text_secondary)
                                                .child(tr_format!(
                                                    "{num_pages} стр.",
                                                    "{num_pages} pp."
                                                )),
                                        ),
                                )
                        }),
                )
        })
        .collect::<Vec<_>>();
        div()
            .id("catalog-grid-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.grid_scroll)
            .child(
                v_flex()
                    .w_full()
                    .p(grid_padding)
                    .gap(grid_gap)
                    .children(rows),
            )
    }
}

impl Render for LibraryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        input_behavior::localize_placeholder(
            &self.search_input,
            "Поиск по названию или тегам",
            window,
            cx,
        );
        input_behavior::localize_placeholder(&self.page_input, "Стр.", window, cx);
        // Всё читаем в локальные значения: цепочка билдера с временными
        // заимствованиями и `cx.listener` конфликтует по заимствованию.
        let palette = current_palette(cx);
        let grid_padding = scaled_px(24., cx);
        let popular = self.is_popular(cx);
        let artist_error = self
            .catalog
            .read(cx)
            .artist_lookup
            .error()
            .map(ApiError::user_message);
        let (shown, total, page, pages, loading, can_prev, can_next, error, title) = {
            let delegate = self.catalog.read(cx);
            let shown = delegate.visible_items().count();
            // Активный пресет фильтров помечает каталог (этап 7b).
            let title = if popular {
                tr("Популярно сейчас")
            } else if let Some(tag) = delegate.displayed_tag() {
                tr_format!("Тег: {}", "Tag: {}", tag.name)
            } else if !delegate.query().is_empty() {
                tr("Поиск")
            } else if delegate.filters_active() {
                tr("Каталог · фильтры")
            } else {
                tr("Каталог")
            };
            (
                shown,
                delegate.total(),
                delegate.page(),
                delegate.pages_count(),
                delegate.loading()
                    || (popular
                        && delegate.tags_loading
                        && delegate.has_tag_filters()
                        && shown == 0),
                delegate.can_prev(),
                delegate.can_next(),
                delegate.error().map(|err| err.user_message()),
                title,
            )
        };
        let width = shelf::content_width(window, cx);
        let followable_tag = self.catalog.read(cx).followable_tag().cloned();
        self.sync_page_input(window, cx, page);
        let compact = width < scaled_px(780., cx);
        let count = total.map_or_else(
            || shown.to_string(),
            |n| tr_format!("{shown} из {n}", "{shown} of {n}"),
        );
        let follow_status = self
            .follow_status
            .as_deref()
            .filter(|_| followable_tag.is_some());
        let title_row = h_flex()
            .flex_1()
            .min_w(scaled_px(240., cx).min((width - grid_padding * 2.).max(px(1.))))
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::BOLD)
                    .text_2xl()
                    .child(title),
            )
            .when_some(followable_tag, |row, tag| {
                row.child(
                    div()
                        .flex_shrink_0()
                        .debug_selector(|| "library-follow-tag".into())
                        .child(
                            Button::new("library-follow-tag")
                                .label(tr_static(if self.followed.contains(&tag.id) {
                                    "Не следить"
                                } else {
                                    "Отслеживать"
                                }))
                                .disabled(self.follow_busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.follow_request = Some(tag.clone());
                                    cx.notify();
                                })),
                        ),
                )
            });
        let mut header = v_flex()
            .size_full()
            .bg(palette.background)
            .child(
                h_flex()
                    .px(grid_padding)
                    .pt_5()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        Button::new("library-back")
                            .large()
                            .label(tr("← Назад"))
                            .disabled(
                                !self.can_go_back
                                    && page == 1
                                    && self.catalog.read(cx).query.is_empty(),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.back = true;
                                cx.notify();
                            })),
                    )
                    .when(!popular, |row| {
                        row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(input_behavior::blur_on_outside(
                                    self.search_input.clone(),
                                    Input::new(&self.search_input)
                                        .prefix(IconName::Search)
                                        .cleanable(true)
                                        .large(),
                                    cx,
                                )),
                        )
                    }),
            )
            .child(
                h_flex()
                    .px(grid_padding)
                    .pt_4()
                    .gap_2()
                    .items_center()
                    .flex_shrink_0()
                    .flex_wrap()
                    .child(title_row)
                    .when(!compact, |e| {
                        e.child(
                            div()
                                .rounded_full()
                                .bg(palette.surface)
                                .text_color(palette.text_secondary)
                                .text_xs()
                                .px_2()
                                .py_1()
                                .child(count),
                        )
                    })
                    .when(!popular, |row| {
                        row.child(
                            Button::new("library-sort")
                                .icon(icon(shelf::SORT, cx))
                                .tooltip(tr_format!(
                                    "Сортировка страницы: {}",
                                    "Sort current page: {}",
                                    self.order.label()
                                ))
                                .when(!compact, |b| b.label(self.order.label()))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.order = this.order.next();
                                    this.grid_scroll.set_offset(point(px(0.), px(0.)));
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("library-density")
                            .icon(icon(
                                if self.dense {
                                    shelf::GRID
                                } else {
                                    shelf::COMPACT
                                },
                                cx,
                            ))
                            .tooltip(tr_static(if self.dense {
                                "Крупные обложки"
                            } else {
                                "Компактная сетка"
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dense = !this.dense;
                                let mut settings = Settings::load();
                                settings.catalog_dense = this.dense;
                                if let Err(err) = settings.save() {
                                    tracing::warn!(%err,"не удалось сохранить вид сетки");
                                }
                                cx.notify();
                            })),
                    )
                    .when(popular, |row| {
                        row.child(
                            Button::new("popular-refresh")
                                .label(tr("Обновить"))
                                .disabled(loading)
                                .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                        )
                    })
                    .when(!popular, |row| {
                        row.child(
                            Button::new("library-prev-page")
                                .label(tr("‹"))
                                .disabled(loading || !can_prev)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.change_page(false, cx)),
                                ),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette.text_secondary)
                                .child(format!("{page} / {pages}")),
                        )
                        .child(
                            Button::new("library-next-page")
                                .label(tr("›"))
                                .disabled(loading || !can_next)
                                .on_click(cx.listener(|this, _, _, cx| this.change_page(true, cx))),
                        )
                    }),
            )
            .when_some(follow_status, |e, status| {
                e.child(
                    div()
                        .px(grid_padding)
                        .text_sm()
                        .text_color(palette.text_secondary)
                        .child(status.text()),
                )
            })
            .when(self.bookmark_error, |e| {
                e.child(
                    div()
                        .px(grid_padding)
                        .text_color(palette.error)
                        .child(tr("Не удалось обновить закладки")),
                )
            });

        let failed = error.is_some();
        if let Some(message) = error {
            header = header.child(
                h_flex()
                    .px_4()
                    .py_2()
                    .gap_2()
                    .flex_wrap()
                    .items_center()
                    .child(div().text_sm().text_color(palette.error).child(message))
                    .child(
                        Button::new("library-retry")
                            .label(tr("Повторить"))
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    ),
            );
        }
        if let Some(message) = artist_error.filter(|_| !loading && !failed) {
            header = header.child(super::artists::error_notice(
                message,
                cx.listener(|this, _, _, cx| {
                    this.request_task = this
                        .catalog
                        .update(cx, |delegate, cx| delegate.retry_artists(cx));
                }),
                cx,
            ));
        }

        header
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(if loading {
                        div()
                            .px_4()
                            .text_sm()
                            .child(tr("Загрузка…"))
                            .into_any_element()
                    } else if failed {
                        div().into_any_element()
                    } else if shown == 0 {
                        div()
                            .px_4()
                            .text_sm()
                            .child(tr("Галереи не найдены"))
                            .into_any_element()
                    } else {
                        self.render_grid(width, cx).into_any_element()
                    }),
            )
            .when(!popular, |view| {
                view.child(
                    h_flex()
                        .justify_center()
                        .gap_2()
                        .flex_wrap()
                        .px(grid_padding)
                        .py_3()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(palette.border)
                        .child(
                            Button::new("library-bottom-prev-page")
                                .label(tr("‹"))
                                .disabled(loading || !can_prev)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.change_page(false, cx)),
                                ),
                        )
                        .child(div().id("library-bottom-page-input").w(rems(5.625)).child(
                            input_behavior::blur_on_outside(
                                self.page_input.clone(),
                                Input::new(&self.page_input).text_center().cleanable(false),
                                cx,
                            ),
                        ))
                        .child(
                            div()
                                .text_sm()
                                .text_color(palette.text_secondary)
                                .child(tr_format!("из {pages}", "of {pages}")),
                        )
                        .child(
                            Button::new("library-bottom-next-page")
                                .label(tr("›"))
                                .disabled(loading || !can_next)
                                .on_click(cx.listener(|this, _, _, cx| this.change_page(true, cx))),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    // Точечный импорт: `use super::*` тянет макросы GPUI и упирается в
    // recursion limit при развёртке `#[test]`.
    use super::{GalleryDelegate, LibraryView, RequestPlan};
    use crate::api::mock::{MockMangaApi, mock_galleries};
    use crate::api::models::{Pagination, Tag};
    use crate::api::{ApiError, TagType};
    use crate::settings::Filters;
    use std::sync::Arc;

    #[gpui::test]
    async fn catalog_recovers_authors_from_incomplete_tag_batches(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        use wiremock::matchers::path;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        cx.executor().allow_parking();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut cards: Vec<_> = mock_galleries().into_iter().take(4).collect();
        cards[0].tag_ids = (1..=100).collect();
        cards[1].tag_ids = vec![101];
        cards[2].tag_ids = vec![101, 102];
        cards[3].tag_ids.clear();
        let first_batch = (1..=100)
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let server = runtime.block_on(async {
            let server = MockServer::start().await;
            Mock::given(path("/galleries"))
                .respond_with(ResponseTemplate::new(200).set_body_json(envelope(cards)))
                .expect(1)
                .mount(&server)
                .await;
            Mock::given(path("/tags/ids"))
                .and(wiremock::matchers::query_param("ids", first_batch))
                .respond_with(ResponseTemplate::new(500))
                .expect(1)
                .mount(&server)
                .await;
            Mock::given(path("/tags/ids"))
                .and(wiremock::matchers::query_param("ids", "101,102"))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                    {"id":101,"type":"artist","name":"Batch author"}
                ])))
                .expect(1)
                .mount(&server)
                .await;
            for (id, names) in [
                (1, vec!["Detail author"]),
                (3, vec!["Batch author", "Second author"]),
                (4, vec![]),
            ] {
                let tags = names.into_iter().enumerate().map(|(i, name)| {
                    serde_json::json!({"id": 101 + i, "type": "artist", "name": name})
                }).collect::<Vec<_>>();
                Mock::given(path(format!("/galleries/{id}")))
                    .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                        "id": id, "media_id": "fixture", "tags": tags
                    })))
                    .expect(1)
                    .mount(&server)
                    .await;
            }
            Mock::given(path("/galleries/2"))
                .respond_with(ResponseTemplate::new(500))
                .expect(0)
                .mount(&server)
                .await;
            server
        });
        let api = Arc::new(crate::api::client::NhentaiClient::with_base_url(&format!(
            "{}/",
            server.uri()
        )));
        let delegate = cx.new(|_| GalleryDelegate::new(api));
        let fetch = delegate.update(cx, |delegate, cx| delegate.fetch(false, cx));
        let (finished, done) = std::sync::mpsc::channel();
        cx.executor()
            .spawn(async move {
                fetch.await;
                let _ = finished.send(());
            })
            .detach();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while let Err(std::sync::mpsc::TryRecvError::Empty) = done.try_recv() {
            cx.run_until_parked();
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(6));
            assert!(
                std::time::Instant::now() < deadline,
                "author lookup did not finish"
            );
            std::thread::yield_now();
        }
        delegate.read_with(cx, |delegate, _| {
            let names: Vec<Vec<_>> = delegate
                .items()
                .iter()
                .map(|item| {
                    delegate
                        .artists(item)
                        .into_iter()
                        .map(|tag| tag.name)
                        .collect()
                })
                .collect();
            assert_eq!(
                names,
                [
                    vec!["Detail author"],
                    vec!["Batch author"],
                    vec!["Batch author", "Second author"],
                    vec![]
                ]
            );
            assert_eq!(delegate.artist_lookup.get(4), Some([].as_slice()));
            assert!(delegate.galleries_missing_artists().is_empty());
            assert!(delegate.artist_lookup.error().is_none());
        });
        runtime.block_on(server.verify());
    }

    #[gpui::test]
    async fn catalog_search_responds_to_input_and_clearing(cx: &mut gpui::TestAppContext) {
        use gpui::Focusable as _;

        cx.update(gpui_component::init);
        let cache =
            std::env::temp_dir().join(format!("nh-rs-search-preview-{}", std::process::id()));
        let test_cache = cache.clone();
        let (view, cx) = cx.add_window_view(move |window, cx| {
            let loader = Arc::new(crate::images::ImageLoader::for_tests(
                vec!["https://unused.invalid".into()],
                1024 * 1024,
                Some(test_cache),
            ));
            // Keep this UI test offline now that visible rows load thumbnails.
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::DynamicImage::new_rgba8(4, 6)
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            for item in mock_galleries() {
                if let Some(path) = item.thumbnail {
                    loader
                        .seed_disk_cache_for_tests(&path, bytes.get_ref())
                        .unwrap();
                }
            }
            LibraryView::build(delegate(), window, cx, loader)
        });
        let initial_count = cx.update(|_, app| view.read(app).catalog.read(app).items().len());
        assert!(initial_count > 0);
        cx.update(|window, app| {
            view.read(app)
                .search_input
                .focus_handle(app)
                .focus(window, app);
        });
        cx.simulate_input("query-with-no-mock-matches");
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(700));
        cx.run_until_parked();
        assert!(cx.update(|_, app| view.read(app).catalog.read(app).waiting_for_input_pause));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(350));
        cx.run_until_parked();
        cx.update(|_, app| {
            let delegate = view.read(app).catalog.read(app);
            assert_eq!(delegate.query(), "query-with-no-mock-matches");
            assert!(!delegate.loading());
            assert!(delegate.items().is_empty());
        });
        cx.update(|window, app| {
            view.update(app, |view, cx| {
                view.search_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                view.submit_search(true, cx);
            });
        });
        cx.run_until_parked();
        assert_eq!(
            cx.update(|_, app| view.read(app).catalog.read(app).items().len()),
            initial_count
        );
        std::fs::remove_dir_all(cache).ok();
    }

    fn delegate() -> GalleryDelegate {
        GalleryDelegate::new(Arc::new(MockMangaApi::new()))
    }

    #[cfg(debug_assertions)]
    #[gpui::test]
    async fn tag_catalog_button_emits_follow_request(cx: &mut gpui::TestAppContext) {
        use gpui::{Modifiers, px, size};

        cx.update(gpui_component::init);
        for tag_type in [TagType::Artist, TagType::Group] {
            let mut tag = crate::api::mock::mock_tags(tag_type).remove(0);
            tag.id = u64::MAX;
            let expected = tag.clone();
            let (view, cx) = cx.add_window_view(move |window, cx| {
                let mut delegate = delegate();
                delegate.tag = Some(tag);
                let loader = Arc::new(crate::images::ImageLoader::for_tests(
                    Vec::new(),
                    1024,
                    None,
                ));
                LibraryView::build(delegate, window, cx, loader)
            });
            cx.simulate_resize(size(px(560.), px(480.)));
            cx.update(|window, app| {
                let _ = window.draw(app);
            });
            let button = cx.debug_bounds("library-follow-tag").unwrap();
            cx.simulate_click(button.center(), Modifiers::none());
            cx.update(|_, app| {
                view.update(app, |view, _| {
                    assert_eq!(view.take_follow_request(), Some(expected));
                    assert!(view.take_follow_request().is_none());
                });
            });
        }
    }

    #[gpui::test]
    async fn exact_group_search_resolves_subscription_and_clears_it_on_new_query(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let expected = crate::api::mock::mock_tags(TagType::Group).remove(1);
        let query = format!(r#"group:"{}""#, expected.name.to_uppercase());
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().to_path_buf();
        let (view, cx) = cx.add_window_view(|window, cx| {
            let loader = Arc::new(crate::images::ImageLoader::for_tests(
                vec!["https://unused.invalid".into()],
                1024 * 1024,
                Some(cache),
            ));
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::DynamicImage::new_rgba8(4, 6)
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            for item in mock_galleries() {
                if let Some(path) = item.thumbnail {
                    loader
                        .seed_disk_cache_for_tests(&path, bytes.get_ref())
                        .unwrap();
                }
            }
            LibraryView::build(delegate(), window, cx, loader)
        });
        let submit = |cx: &mut gpui::VisualTestContext, query: &str| {
            cx.update(|window, app| {
                view.update(app, |view, cx| {
                    view.search_input.update(cx, |input, cx| {
                        input.set_value(query.to_owned(), window, cx);
                    });
                    view.submit_search(true, cx);
                });
            });
            cx.run_until_parked();
        };

        submit(cx, &query);
        cx.update(|_, app| {
            let delegate = view.read(app).catalog.read(app);
            assert_eq!(delegate.followable_tag(), Some(&expected));
            assert!(!delegate.items().is_empty());
        });

        submit(cx, r#"group:"group 2""#);
        cx.update(|_, app| assert!(view.read(app).catalog.read(app).followable_tag().is_none()));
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
            ..Default::default()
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

    /// Поле пагинации принимает только существующую другую страницу и ждёт
    /// завершения загрузки; Enter по текущей странице не создаёт запрос.
    #[test]
    fn requested_page_validates_input_and_loading_state() {
        assert_eq!(super::requested_page(" 3 ", 1, 5, false), Some(3));
        assert_eq!(super::requested_page("1", 1, 5, false), None);
        assert_eq!(super::requested_page("0", 1, 5, false), None);
        assert_eq!(super::requested_page("6", 1, 5, false), None);
        assert_eq!(super::requested_page("page", 1, 5, false), None);
        assert_eq!(super::requested_page("3", 1, 5, true), None);
    }

    /// Обычная перерисовка не заменяет редактируемый номер текущей страницей.
    #[test]
    fn page_input_only_syncs_when_catalog_page_changes() {
        assert!(super::page_input_needs_sync(0, 1));
        assert!(!super::page_input_needs_sync(1, 1));
        assert!(super::page_input_needs_sync(1, 2));
    }

    #[tokio::test]
    async fn catalog_artist_links_match_details_and_preserve_filter_scope() {
        let api: crate::api::ApiHandle = Arc::new(MockMangaApi::new());
        let mut delegate = GalleryDelegate::new(api.clone());
        delegate.items = crate::api::mock::mock_galleries();
        let ids = delegate.missing_tag_ids();
        assert_eq!(
            ids.len(),
            ids.iter().collect::<std::collections::HashSet<_>>().len()
        );
        let mut tags = api.tags_by_ids(&ids).await.unwrap();
        tags.reverse();
        delegate.remember_tags(tags);
        let item = &delegate.items[0];
        let artists = delegate.artists(item);
        assert_eq!(artists, api.gallery(item.id).await.unwrap().artists());
        assert_eq!(artists.len(), 2);
        for artist in artists {
            let filters = Filters::default();
            let plan = RequestPlan::for_tag(&artist, &filters);
            let page = plan.request(&api, 1, 25).await.unwrap();
            assert!(page.result.iter().any(|g| g.id == item.id));
            assert!(page.result.iter().all(|g| g.tag_ids.contains(&artist.id)));
            let filters = Filters {
                language: Some("english".into()),
                ..filters
            };
            let plan = RequestPlan::for_tag(&artist, &filters);
            assert!(
                matches!(plan,RequestPlan::Search{ref query,..} if query.contains("artist:") && query.contains(&artist.name) && query.contains("language:english"))
            );
        }
    }

    #[tokio::test]
    async fn popular_keeps_server_order_and_checks_filters_before_showing_cards() {
        use crate::settings::{PageFilter, PageOp};
        let mut delegate = delegate();
        delegate.popular = true;
        delegate.filters = Filters {
            language: Some("English".into()),
            exclude_tags: vec!["blocked-tag".into()],
            pages: Some(PageFilter {
                op: PageOp::AtLeast,
                count: 5,
            }),
            sort: Some("date".into()),
        };
        assert_eq!(delegate.plan(), RequestPlan::Popular);
        assert_eq!(
            delegate
                .plan()
                .request(&delegate.api, 1, 25)
                .await
                .unwrap()
                .result
                .len(),
            10
        );
        let mut cards = mock_galleries();
        cards.truncate(5);
        cards.reverse();
        for item in &mut cards {
            item.num_pages = 5;
            item.tag_ids = vec![401];
        }
        cards[1].tag_ids.push(402);
        cards[2].tag_ids.push(403);
        cards[3].num_pages = 4;
        delegate.apply_page(envelope(cards));
        assert_eq!(delegate.visible_items().count(), 0);
        let tags = serde_json::from_value(serde_json::json!([
            {"id":401,"type":"language","name":"english"},
            {"id":402,"type":"tag","name":"Blocked Tag"}
        ]))
        .unwrap();
        delegate.tags.remember(&[401, 402, 403], tags);
        assert_eq!(
            delegate
                .visible_items()
                .map(|item| item.id)
                .collect::<Vec<_>>(),
            [5, 1]
        );
        assert!(!delegate.can_next());
        delegate.set_error(ApiError::Unauthorized("mock".into()));
        assert!(delegate.error.is_some());
        assert!(!delegate.take_key_rejected());
    }
}
