//! Экран Reader (§8 `AGENTS.md`, этап 5): чтение галереи.
//!
//! Вертикальная виртуализированная прокрутка страниц: список — нативный
//! [`gpui::list`] + [`ListState`] (виртуализация из коробки);
//! высота каждой страницы известна заранее из `PageInfo.width/height` —
//! плейсхолдер резервирует место, скролл не прыгает (§8).
//!
//! Загрузка страниц — через [`ImageLoaderHandle`](crate::images::ImageLoader):
//! кэш память → диск → сеть с ротацией зеркал. Предзагрузка следующих
//! [`PRELOAD_PAGES`](const.PRELOAD_PAGES) страниц (§8: по умолчанию 3)
//! запускается из обработчика прокрутки и из отрисовки видимых элементов;
//! дедупликация — множество `loading`. Блокирующие части (декодирование,
//! дисковый кэш) выполняются пулом `background_executor` (§7), reqwest-фьючерсы
//! — через [`async_compat::Compat`] (у исполнителя GPUI нет tokio-контекста);
//! результат применяется на главном потоке; при выходе с экрана незавершённые
//! загрузки становятся no-op (слабая ссылка на сущность не апгрейдится — §7:
//! «отмена: drop задач»).
//!
//! Навигация: Details → «Читать» → Reader → «Назад» → Details. Флаги
//! `back`/`read` забирает AppView (паттерн §6.2: notify → take).
//!
//! Этап 8a: ридер может открыться с заданной страницы («Продолжить со
//! стр. N» из истории чтения — якорь прокрутки списка); при выходе
//! AppView записывает посещённую страницу в историю чтения
//! ([`crate::store`], [`history_entry`](ReaderView::history_entry)).

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::{h_flex, v_flex};

use crate::api::models::{Gallery, PageInfo};
use crate::images::{DecodedImage, ImageLoaderHandle};
use crate::ui::theme::current_palette;

/// Страниц к предзагрузке за видимой областью (§8: по умолчанию 3).
const PRELOAD_PAGES: usize = 3;

/// Страниц к предзагрузке при первом показе (первый экран).
const INITIAL_PRELOAD: usize = 4;

/// Запас измеряемой области над/под видимой (px): соседние страницы
/// измеряются заранее, прокрутка не дёргается.
const LIST_OVERDRAW: Pixels = px(600.);

/// Высота плейсхолдера, если размеры страницы неизвестны (px).
const FALLBACK_PAGE_HEIGHT: Pixels = px(800.);

/// Содержимое одной страницы списка: загруженное изображение, ошибка
/// загрузки или плейсхолдер «загружается».
enum PageContent {
    /// Изображение декодировано (кэш ридера).
    Image(Arc<DecodedImage>),
    /// Загрузка завершилась ошибкой (сообщение для пользователя).
    Error(String),
    /// Не загружено (плейсхолдер нужной высоты, §8).
    Loading,
}

/// Экран Reader: страницы галереи с предзагрузкой.
pub struct ReaderView {
    gallery: Gallery,
    loader: ImageLoaderHandle,
    list_state: ListState,
    /// Индекс → декодированное изображение.
    pages: HashMap<usize, Arc<DecodedImage>>,
    /// Индекс → сообщение об ошибке загрузки (для пользователя).
    errors: HashMap<usize, String>,
    /// Индексы страниц в полёте (дедупликация предзагрузки).
    loading: HashSet<usize>,
    /// Текущая страница (1-based) — индикатор в шапке.
    current_page: usize,
    /// Запрошен возврат (AppView забирает через `take_back`).
    back: bool,
}

impl ReaderView {
    /// Создаёт экран для загруженной галереи.
    ///
    /// `loader` — общий загрузчик изображений (AppView создаёт один на
    /// приложение). `start_page` — страница (1-based), с которой открывается
    /// ридер: «Продолжить со стр. N» из истории чтения (этап 8a); `0` и `1` —
    /// первая страница. Предзагрузка первой пачки страниц запускается сразу
    /// вокруг стартовой страницы.
    pub fn new(
        gallery: Gallery,
        loader: ImageLoaderHandle,
        start_page: usize,
        cx: &mut Context<Self>,
    ) -> Self {
        let count = gallery.pages.len();
        let list_state = ListState::new(count, ListAlignment::Top, LIST_OVERDRAW);
        // Индекс стартовой страницы: «Продолжить со стр. N» (этап 8a). За
        // пределами списка — первая страница.
        let start = start_page.saturating_sub(1).min(count.saturating_sub(1));
        let mut view = Self {
            gallery,
            loader: loader.clone(),
            list_state: list_state.clone(),
            pages: HashMap::new(),
            errors: HashMap::new(),
            loading: HashSet::new(),
            current_page: start + 1,
            back: false,
        };
        view.setup_scroll_handler(cx);
        // Открытие с заданной страницы: якорь прокрутки к пункту списка —
        // список резолвит его при первом layout (страницы выше якоря не
        // рендерятся, прокрутка не «прыгает»).
        if start > 0 {
            view.list_state.scroll_to(ListOffset {
                item_ix: start,
                offset_in_item: px(0.),
            });
        }
        // Первичная предзагрузка: стартовая страница + следующий экран.
        let end = start.saturating_add(INITIAL_PRELOAD).min(count);
        view.schedule_preload(start..end, cx);
        view
    }

    /// Текущая страница (1-based) — для записи истории чтения при выходе.
    pub fn current_page(&self) -> usize {
        self.current_page
    }

    /// Снимок для истории чтения (этап 8a): `(id, название, число страниц,
    /// последняя страница)`. AppView записывает его в `history.json` при
    /// выходе из ридера.
    pub fn history_entry(&self) -> (u64, String, u32, usize) {
        (
            self.gallery.id,
            self.gallery.display_title().to_string(),
            self.gallery.num_pages.max(self.gallery.pages.len() as u32),
            self.current_page,
        )
    }

    /// Подписывает обработчик прокрутки: обновляет текущую страницу и
    /// предзагружает видимую область + [`PRELOAD_PAGES`] впереди.
    fn setup_scroll_handler(&self, cx: &Context<Self>) {
        let weak = cx.weak_entity();
        self.list_state
            .set_scroll_handler(move |event, _window, cx| {
                weak.update(cx, |view, cx| {
                    let page = event.visible_range.start.saturating_add(1);
                    let changed = view.current_page != page;
                    view.current_page = page;
                    view.schedule_preload(event.visible_range.clone(), cx);
                    if changed {
                        cx.notify();
                    }
                })
                .ok();
            });
    }

    /// Запрошен ли возврат (AppView: показать Details).
    pub fn back_requested(&self) -> bool {
        self.back
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    /// Предзагружает страницы видимой области + [`PRELOAD_PAGES`] впереди.
    fn schedule_preload(&mut self, visible: Range<usize>, cx: &mut Context<Self>) {
        let count = self.gallery.pages.len();
        let end = visible
            .end
            .min(count)
            .saturating_add(PRELOAD_PAGES)
            .min(count);
        for ix in visible.start..end {
            self.spawn_load(ix, cx);
        }
    }

    /// Запускает загрузку одной страницы (дедупликация через `loading`).
    ///
    /// Блокирующие части (декодирование, диск) выполняются пулом
    /// `background_executor` (§7), применение результата — на главном
    /// потоке. Если экран уже закрыт, слабая ссылка не апгрейдится и задача
    /// тихо завершается (отмена при выходе с экрана, §7).
    fn spawn_load(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.pages.contains_key(&ix) || self.errors.contains_key(&ix) || !self.loading.insert(ix)
        {
            return;
        }
        let Some(page) = self.gallery.pages.get(ix) else {
            self.loading.remove(&ix);
            return;
        };
        let path = page.path.clone();
        let loader = self.loader.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            // Тяжёлая часть (сеть, декодирование, диск) — в фоновом пуле.
            // reqwest-фьючерс обернут в [`async_compat::Compat`] (§7): у
            // исполнителя GPUI нет tokio-контекста, Compat входит в него на
            // каждом poll (тот же приём, что в `api::client`).
            let result = cx
                .background_executor()
                .spawn(async_compat::Compat::new(async move {
                    loader.load(&path).await
                }))
                .await;
            this.update(cx, |view, cx| {
                view.loading.remove(&ix);
                match result {
                    Ok(decoded) => {
                        view.pages.insert(ix, decoded);
                    }
                    Err(err) => {
                        view.errors.insert(ix, err.user_message().to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ReaderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.gallery.pages.len();
        let current = self.current_page;
        let list_state = self.list_state.clone();
        let weak = cx.weak_entity();
        let palette = current_palette(cx);

        let header = h_flex()
            .px_4()
            .py_2()
            .gap_2()
            .items_center()
            .child(
                Button::new("reader-back")
                    .label("← Назад")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    })),
            )
            .child(div().text_sm().child(format!("Стр. {current} / {total}")))
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(self.gallery.display_title().to_string()),
            );

        // Вертикальный flex: шапка сверху, список занимает остаток высоты
        // (`flex_1` в колонке — это высота, а не ширина).
        v_flex().size_full().child(header).child(
            div()
                .flex_1()
                .overflow_hidden()
                .child(list(list_state, move |ix, window, cx| {
                    render_page(ix, window, cx, &weak)
                })),
        )
    }
}

/// Отрисовка одной страницы списка: изображение, ошибка с «Повторить» или
/// плейсхолдер нужной высоты (§8: «плейсхолдеры нужной высоты»).
fn render_page(
    ix: usize,
    window: &mut Window,
    cx: &mut App,
    weak: &WeakEntity<ReaderView>,
) -> AnyElement {
    let viewport_width = window.viewport_size().width;
    let Some((height, content)) = weak
        .read_with(cx, |view, _| {
            let page = view.gallery.pages.get(ix)?;
            let height = placeholder_height(page, viewport_width);
            let content = if let Some(decoded) = view.pages.get(&ix) {
                PageContent::Image(decoded.clone())
            } else if let Some(message) = view.errors.get(&ix) {
                PageContent::Error(message.clone())
            } else {
                PageContent::Loading
            };
            Some((height, content))
        })
        .ok()
        .flatten()
    else {
        // Сущность освобождена или страницы нет — пустой элемент.
        return div().into_any_element();
    };

    match content {
        PageContent::Image(decoded) => div()
            .h(height)
            .w_full()
            .child(img(decoded.image.clone()).w_full().h_full())
            .into_any_element(),
        PageContent::Error(message) => {
            let palette = current_palette(cx);
            let retry_weak = weak.clone();
            div()
                .h(height)
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .child(div().text_sm().text_color(palette.error).child(message))
                .child(
                    Button::new(format!("reader-retry-{ix}"))
                        .label("Повторить")
                        .on_click(move |_event, _window, cx| {
                            retry_weak
                                .update(cx, |view, cx| {
                                    view.errors.remove(&ix);
                                    view.spawn_load(ix, cx);
                                    cx.notify();
                                })
                                .ok();
                        }),
                )
                .into_any_element()
        }
        PageContent::Loading => {
            // Страница видна, но не загружена — запустить загрузку
            // (дедупликация внутри `spawn_load`). Покрывает прыжки по
            // скроллбару и изменение размера окна.
            weak.update(cx, |view, cx| view.spawn_load(ix, cx)).ok();
            let palette = current_palette(cx);
            div()
                .h(height)
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(palette.text_secondary)
                        .child(format!("Страница {} — загружается…", ix + 1)),
                )
                .into_any_element()
        }
    }
}

/// Высота плейсхолдера страницы: пропорции `PageInfo` × ширина окна (§8:
/// «плейсхолдеры нужной высоты (чтобы не прыгал скролл)»). При неизвестных
/// размерах — [`FALLBACK_PAGE_HEIGHT`].
fn placeholder_height(page: &PageInfo, viewport_width: Pixels) -> Pixels {
    if page.width == 0 || page.height == 0 {
        return FALLBACK_PAGE_HEIGHT;
    }
    let ratio = page.height as f32 / page.width as f32;
    px(f32::from(viewport_width) * ratio).max(px(1.))
}

#[cfg(test)]
mod tests {
    use super::{FALLBACK_PAGE_HEIGHT, ReaderView, placeholder_height};
    use crate::api::mock::mock_gallery;
    use crate::api::models::PageInfo;
    use crate::images::ImageLoader;
    use gpui::{TestAppContext, px};
    use std::sync::Arc;

    fn page(width: u32, height: u32) -> PageInfo {
        PageInfo {
            number: 1,
            path: "galleries/000001/1.jpg".into(),
            width,
            height,
            thumbnail: None,
            thumbnail_width: None,
            thumbnail_height: None,
        }
    }

    /// Тестовые PNG-байты (однотонное изображение).
    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        use image::{DynamicImage, ImageFormat};
        let image = DynamicImage::new_rgb8(width, height);
        let mut buffer = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut buffer), ImageFormat::Png)
            .expect("encode png");
        buffer
    }

    /// Каталог тестового дискового кэша (уникален на тест, чистый).
    fn test_cache_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nh-rs-reader-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        dir
    }

    /// Пропорции страницы сохраняются: высота = ширина окна × (h / w).
    #[test]
    fn placeholder_height_preserves_aspect_ratio() {
        // 1000×1500 при ширине окна 500 → высота 750.
        assert_eq!(placeholder_height(&page(1000, 1500), px(500.)), px(750.));
        // Широкая страница: 1500×1000 при 500 → ≈333.
        let wide = placeholder_height(&page(1500, 1000), px(500.));
        assert!(((px(333.)..=px(334.)).contains(&wide)), "wide={wide:?}");
    }

    /// Неизвестные размеры (0×0) — запасная высота, без паники/деления.
    #[test]
    fn placeholder_height_fallback_for_unknown_size() {
        assert_eq!(
            placeholder_height(&page(0, 0), px(500.)),
            FALLBACK_PAGE_HEIGHT
        );
        // Нулевая ширина окна не даёт отрицательной высоты.
        assert!(placeholder_height(&page(1000, 1500), px(0.)) >= px(0.));
    }

    /// Ридер в headless-окне (`TestAppContext`): страницы из дискового
    /// кэша загружаются и список рендерится. Поймал бы ошибки пайплайна
    /// отрисовки (list prepaint → `render_page` → `weak.update`) и проверяет
    /// цепочку `spawn_load` до состояния: GPUI-задача → `background_executor`
    /// → `Compat` → `load()` (ветка кэша) → состояние → `notify`.
    #[gpui::test]
    async fn reader_renders_pages_from_disk_cache(cx: &mut TestAppContext) {
        // Как и в `main`: gpui-component требует инициализации (Theme и др.).
        cx.update(gpui_component::init);
        let dir = test_cache_dir("disk");
        let loader = Arc::new(ImageLoader::for_tests(
            vec!["https://unused.invalid".into()],
            16 * 1024 * 1024,
            Some(dir.clone()),
        ));
        let gallery = mock_gallery(42);
        let expected = gallery.pages.len();
        let bytes = png_bytes(800, 1200);
        for page in &gallery.pages {
            loader
                .seed_disk_cache_for_tests(&page.path, &bytes)
                .expect("seed disk cache");
        }

        let (view, cx) = cx.add_window_view(move |_window, cx| {
            ReaderView::new(gallery.clone(), loader.clone(), 1, cx)
        });
        cx.run_until_parked();

        let (pages, errors) = cx.update(|_, app| {
            let view = view.read(app);
            (view.pages.len(), view.errors.len())
        });
        assert_eq!(errors, 0, "ошибки загрузки страниц");
        assert_eq!(pages, expected, "все страницы из кэша");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Ридер грузит страницы по «сети» (wiremock на localhost) — регрессионный
    /// тест обёртки [`async_compat::Compat`] в `spawn_load`: у исполнителя
    /// GPUI нет tokio-контекста, без Compat `loader.load()` паникует «no
    /// reactor running» (§7).
    ///
    /// Два приёмов для недетерминированного участка:
    /// - wiremock живёт на отдельном многопоточном Tokio-рантайме (у
    ///   `#[gpui::test]` своего рантайма нет), держим до конца теста;
    /// - `allow_parking()`: TestScheduler иначе считает пробуждения задач из
    ///   потоков реального I/O (fallback-рантайм async-compat) ошибкой
    ///   недетерминированности; этот режим и создан для «настоящего I/O в
    ///   иначе детерминированном тесте» (см. документацию gpui).
    #[gpui::test]
    async fn reader_loads_pages_over_network(cx: &mut TestAppContext) {
        // Как и в `main`: gpui-component требует инициализации (Theme и др.).
        cx.update(gpui_component::init);
        cx.executor().allow_parking();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .build()
            .expect("tokio runtime");
        let server = runtime.block_on(async {
            let server = wiremock::MockServer::start().await;
            wiremock::Mock::given(wiremock::matchers::method("GET"))
                .respond_with(
                    wiremock::ResponseTemplate::new(200).set_body_bytes(png_bytes(800, 1200)),
                )
                .mount(&server)
                .await;
            server
        });

        let loader = Arc::new(ImageLoader::for_tests(
            vec![server.uri()],
            16 * 1024 * 1024,
            None,
        ));
        let gallery = mock_gallery(7);
        let expected = gallery.pages.len();
        let (view, cx) = cx.add_window_view(move |_window, cx| {
            ReaderView::new(gallery.clone(), loader.clone(), 1, cx)
        });

        // Сеть настоящая: ждём завершения с таймаутом (на ошибке тест не
        // виснет вечно).
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        let (pages, errors) = loop {
            cx.run_until_parked();
            let state = cx.update(|_, app| {
                let view = view.read(app);
                (view.pages.len(), view.errors.len())
            });
            if state.0 == expected || state.1 > 0 || std::time::Instant::now() > deadline {
                break state;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };

        assert_eq!(errors, 0, "ошибки загрузки страниц");
        assert_eq!(pages, expected, "страницы загружены через Compat");
        // Рантайм и сервер намеренно не дропаем: пул соединений reqwest
        // (fallback-рантайм async-compat) может держать соединения, а
        // порядок дропов способен привести к deadlock.
        std::mem::forget(server);
        std::mem::forget(runtime);
    }
}
