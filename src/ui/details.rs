//! Экран Details (§3 `AGENTS.md`, этап 4): страница тайтла.
//!
//! Загружает детали галереи из [`MangaApi`](crate::api::MangaApi)
//! (`GET /galleries/{id}`):
//! название, media_id, число страниц, теги и список страниц
//! ([`PageInfo`](crate::api::models::PageInfo): номер и размеры).
//! Состояния — загрузка / успешно / ошибка; при ошибке показывается
//! [`ApiError::user_message`] и кнопка «Повторить». Данные — `MockMangaApi`
//! или реальный клиент; контента реального сервиса нет (README, раздел 16
//! `AGENTS.md`).
//!
//! Кнопка «Назад» фиксирует [`DetailsView::back`]; AppView наблюдает за
//! сущностью и навигирует в Library (паттерн §6.2: выбор → notify → take).
//!
//! Этап 8a: переключатель закладки («☆ В избранное» / «★ В избранном»,
//! локальное хранилище [`crate::store`]) и «Продолжить со стр. N» — если в
//! истории чтения есть запись, ридер открывается с этой страницы.
//!
//! Этап 8b (§8, «оффлайн-кэш страниц»): кнопка «Скачать для оффлайн»
//! прогоняет все страницы галереи через [`ImageLoader`](crate::images::ImageLoader)
//! (память → диск → сеть; семафор внутри загрузчика ограничивает параллелизм, §7): страницы
//! оседают в дисковом кэше, ридер позже открывает их без сети. Прогресс
//! («Скачано N/M») — на самой кнопке; ошибки отдельных страниц пропускаются
//! и суммируются.
//!
//! Этап 9a (§3, «выгрузка манги (архив или торрент)»): кнопка «Сохранить
//! CBZ» выгружает галерею в ZIP-архив страниц (оригинальные байты через
//! [`ImageLoader`](crate::images::ImageLoader)::`load_raw`, запись —
//! [`CbzBuilder`] в каталог загрузок). Прогресс и
//! результат — на кнопке; ошибки отдельных страниц пропускаются.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::Button;
use gpui_component::{h_flex, v_flex};

use crate::api::models::{Gallery, Tag};
use crate::api::{ApiError, ApiHandle};
use crate::export::{CbzBuilder, ExportError, sanitize_stem};
use crate::images::ImageLoaderHandle;
use crate::store;
use crate::ui::theme::current_palette;

/// Прогресс оффлайн-скачивания (этап 8b): сколько страниц осело в кэше.
struct OfflineProgress {
    /// Всего страниц в галерее.
    total: usize,
    /// Страниц успешно загружено (осели в кэше).
    done: usize,
    /// Страниц с ошибкой загрузки (пропущены, §8: ридер перезапросит).
    failed: usize,
    /// Задача ещё выполняется (кнопка показывает прогресс).
    running: bool,
}

/// Прогресс экспорта CBZ (этап 9a): сколько страниц попало в архив.
struct ExportProgress {
    /// Всего страниц в галерее.
    total: usize,
    /// Страниц успешно записано в архив.
    done: usize,
    /// Страниц с ошибкой (пропущены; архив записан из остальных).
    failed: usize,
    /// Задача ещё выполняется (кнопка показывает прогресс).
    running: bool,
    /// Путь к готовому архиву (после завершения).
    path: Option<PathBuf>,
    /// Сообщение об ошибке (экспорт не удался).
    error: Option<String>,
}

/// Состояние экрана деталей.
enum DetailsState {
    /// Запрос в полёте.
    Loading,
    /// Детали загружены.
    Loaded(Box<Gallery>),
    /// Запрос завершился ошибкой.
    Err(ApiError),
}

/// Экран Details: карточка галереи.
pub struct DetailsView {
    api: ApiHandle,
    /// Общий загрузчик изображений (этап 8b: оффлайн-скачивание прогоняет
    /// страницы через него — оседают в дисковом кэше).
    loader: ImageLoaderHandle,
    /// ID загружаемой галереи.
    id: u64,
    state: DetailsState,
    /// Прогресс оффлайн-скачивания (этап 8b); `None` — ещё не запускалось.
    offline: Option<OfflineProgress>,
    /// Прогресс экспорта CBZ (этап 9a); `None` — ещё не запускалось.
    export: Option<ExportProgress>,
    /// Запрошен возврат в Library (AppView забирает через `take_back`).
    back: bool,
    /// Запрошено открытие ридера (AppView забирает через `take_read`).
    read: bool,
    /// Выбран тег (этап 7a): AppView забирает через `take_tag_clicked`
    /// и открывает галереи с тегом (`GET /galleries/tagged`).
    tag_clicked: Option<Tag>,
    /// Сервер отклонил ключ (401/403): ленивая валидация (§6, этап 6).
    /// AppView забирает флаг через [`take_key_rejected`](Self::take_key_rejected)
    /// и возвращает пользователя на Onboarding.
    key_rejected: bool,
    /// Галерея в избранном (этап 8a): состояние локального хранилища
    /// (`store.rs`), читается при создании экрана.
    bookmarked: bool,
    /// Запрошено открытие ридера с заданной страницы (этап 8a: «Продолжить
    /// со стр. N» из истории чтения). AppView забирает через `take_read_from`.
    read_from: Option<usize>,
}

impl DetailsView {
    /// Создаёт экран и запускает загрузку деталей галереи с указанным ID.
    ///
    /// `loader` — общий загрузчик изображений приложения (AppView создаёт
    /// один): кнопка «Скачать для оффлайн» (этап 8b) прогоняет страницы
    /// через него, они оседают в дисковом кэше.
    pub fn new(api: ApiHandle, loader: ImageLoaderHandle, id: u64, cx: &mut Context<Self>) -> Self {
        let view = Self {
            api: api.clone(),
            loader,
            id,
            state: DetailsState::Loading,
            offline: None,
            export: None,
            back: false,
            read: false,
            tag_clicked: None,
            key_rejected: false,
            bookmarked: store::is_bookmarked(id),
            read_from: None,
        };
        view.fetch(cx);
        view
    }

    /// Запускает (или перезапускает) загрузку деталей.
    fn fetch(&self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let id = self.id;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            match api.gallery(id).await {
                Ok(gallery) => {
                    this.update(cx, |view, cx| {
                        view.state = DetailsState::Loaded(Box::new(gallery));
                        cx.notify();
                    })
                    .ok();
                }
                Err(err) => {
                    this.update(cx, |view, cx| {
                        // Ленивая валидация ключа (§6, этап 6): 401/403 —
                        // AppView удалит ключ и вернёт на Onboarding.
                        if matches!(err, ApiError::Unauthorized(_)) {
                            view.key_rejected = true;
                        }
                        view.state = DetailsState::Err(err);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// «Повторить» после ошибки.
    fn retry(&mut self, cx: &mut Context<Self>) {
        self.state = DetailsState::Loading;
        cx.notify();
        self.fetch(cx);
    }

    /// Запрошен ли возврат (AppView: показать Library).
    pub fn back_requested(&self) -> bool {
        self.back
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    /// Запрошено ли открытие ридера (AppView: показать Reader, этап 5).
    pub fn read_requested(&self) -> bool {
        self.read
    }

    /// Забирает запрос открытия ридера.
    pub fn take_read(&mut self) -> bool {
        std::mem::take(&mut self.read)
    }

    /// Забирает выбранный тег (AppView: открыть галереи с тегом, этап 7a).
    pub fn take_tag_clicked(&mut self) -> Option<Tag> {
        std::mem::take(&mut self.tag_clicked)
    }

    /// Забирает флаг «ключ отклонён сервисом» (AppView).
    pub fn take_key_rejected(&mut self) -> bool {
        std::mem::take(&mut self.key_rejected)
    }

    /// Забирает запрос открытия ридера с заданной страницы (AppView,
    /// этап 8a: «Продолжить со стр. N»).
    pub fn take_read_from(&mut self) -> Option<usize> {
        std::mem::take(&mut self.read_from)
    }

    /// Переключает закладку (этап 8a): запись в локальное хранилище
    /// (`store.rs`) и обновление состояния кнопки.
    fn toggle_bookmark(&mut self, title: String, num_pages: u32, cx: &mut Context<Self>) {
        match store::toggle_bookmark(self.id, &title, num_pages) {
            Ok(bookmarked) => self.bookmarked = bookmarked,
            Err(err) => {
                tracing::warn!(%err, "не удалось переключить закладку");
            }
        }
        cx.notify();
    }

    /// Запускает оффлайн-скачивание всех страниц галереи (этап 8b, §7:
    /// загрузка/декодирование — в `background_executor`). Параллелизм
    /// ограничивает семафор внутри
    /// [`ImageLoader`](crate::images::ImageLoader) (4); задачи на страницы
    /// независимы, прогресс суммируется атомарным счётчиком. Ошибки
    /// отдельных страниц пропускаются и учитываются отдельно — ридер при
    /// открытии перезапросит отсутствующие (§8).
    fn start_offline_download(&mut self, cx: &mut Context<Self>) {
        let DetailsState::Loaded(gallery) = &self.state else {
            return;
        };
        // Повторный запуск во время выполнения — no-op (кнопка показывает
        // прогресс; после завершения повторное нажатие перечитывает кэш).
        if self.offline.as_ref().is_some_and(|p| p.running) {
            return;
        }
        let paths: Vec<String> = gallery.pages.iter().map(|page| page.path.clone()).collect();
        let total = paths.len();
        if total == 0 {
            return;
        }
        self.offline = Some(OfflineProgress {
            total,
            done: 0,
            failed: 0,
            running: true,
        });
        cx.notify();

        let loader = self.loader.clone();
        let done_count = Arc::new(AtomicUsize::new(0));
        let failed_count = Arc::new(AtomicUsize::new(0));
        for path in paths {
            let loader = loader.clone();
            let done_count = done_count.clone();
            let failed_count = failed_count.clone();
            let log_path = path.clone();
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                // Тяжёлая часть (сеть, декодирование, диск) — в фоновом
                // пуле (§7); reqwest-фьючерс через `Compat` (как в ридере).
                let result = cx
                    .background_executor()
                    .spawn(async_compat::Compat::new(async move {
                        loader.load(&path).await
                    }))
                    .await;
                if result.is_ok() {
                    done_count.fetch_add(1, Ordering::Relaxed);
                } else {
                    tracing::warn!(
                        path = %log_path,
                        "страница не скачалась для оффлайн-режима"
                    );
                    failed_count.fetch_add(1, Ordering::Relaxed);
                }
                let done = done_count.load(Ordering::Relaxed);
                let failed = failed_count.load(Ordering::Relaxed);
                let finished = done + failed;
                this.update(cx, |view, cx| {
                    if let Some(progress) = view.offline.as_mut() {
                        progress.done = done;
                        progress.failed = failed;
                        if finished >= progress.total {
                            progress.running = false;
                        }
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
    }

    /// Надпись кнопки оффлайн-скачивания (этап 8b): чистая функция —
    /// юнит-тестируемая.
    fn offline_button_label(progress: Option<&OfflineProgress>) -> String {
        match progress {
            None => "Скачать для оффлайн".to_string(),
            Some(p) if p.running => format!("Скачано {}/{}…", p.done, p.total),
            Some(p) if p.failed == 0 => format!("Оффлайн: {} стр.", p.done),
            Some(p) => format!("Оффлайн: {}/{} (ошибок: {})", p.done, p.total, p.failed),
        }
    }

    /// Фиксирует ошибку экспорта CBZ в состоянии экрана (этап 9a).
    fn set_export_error(&mut self, message: String) {
        if let Some(progress) = self.export.as_mut() {
            progress.running = false;
            progress.error = Some(message);
        }
    }

    /// Запускает экспорт галереи в CBZ (этап 9a, §3 «выгрузка манги»):
    /// байты страниц — [`ImageLoader::load_raw`](crate::images::ImageLoader::load_raw)
    /// (диск → сеть, оригинальное качество, без декодирования), запись —
    /// [`CbzBuilder`] (Stored, временный файл + rename) в каталог загрузок
    /// (`directories::UserDirs::download_dir`). Загрузки последовательные — архив
    /// собирается в порядке страниц; прогресс — на кнопке. Ошибки отдельных
    /// страниц пропускаются и суммируются: архив пишется из остальных.
    /// Выход с экрана отменяет задачу (drop, §7).
    fn start_export(&mut self, cx: &mut Context<Self>) {
        let DetailsState::Loaded(gallery) = &self.state else {
            return;
        };
        // Повторный запуск во время выполнения — no-op (кнопка показывает
        // прогресс).
        if self.export.as_ref().is_some_and(|p| p.running) {
            return;
        }
        let pages: Vec<(u32, String)> = gallery
            .pages
            .iter()
            .map(|page| (page.number, page.path.clone()))
            .collect();
        let total = pages.len();
        if total == 0 {
            return;
        }
        let id = gallery.id;
        let title = gallery.display_title().to_string();
        self.export = Some(ExportProgress {
            total,
            done: 0,
            failed: 0,
            running: true,
            path: None,
            error: None,
        });
        cx.notify();

        let loader = self.loader.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            // Каталог загрузок (§9a): недоступность каталогов не фатальна для
            // приложения, но экспорт без него невозможен.
            let dir = directories::UserDirs::new()
                .and_then(|dirs| dirs.download_dir().map(|dir| dir.to_path_buf()));
            let Some(dir) = dir else {
                this.update(cx, |view, cx| {
                    view.set_export_error(ExportError::NoDownloadDir.user_message());
                    cx.notify();
                })
                .ok();
                return;
            };

            // Конструктор архива: временный файл + rename (атомарность).
            let stem = sanitize_stem(&title, id);
            let mut builder = match CbzBuilder::create(&dir, &stem) {
                Ok(builder) => builder,
                Err(err) => {
                    this.update(cx, |view, cx| {
                        view.set_export_error(err.user_message());
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };

            let mut done = 0usize;
            let mut failed = 0usize;
            for (number, path) in pages {
                // Тяжёлая часть (сеть, диск) — в фоновом пуле (§7);
                // reqwest-фьючерс через `Compat` (как в ридере).
                let fetch_path = path.clone();
                let page_loader = loader.clone();
                let result = cx
                    .background_executor()
                    .spawn(async_compat::Compat::new(async move {
                        page_loader.load_raw(&fetch_path).await
                    }))
                    .await;
                let bytes = match result {
                    Ok(bytes) => bytes,
                    Err(err) => {
                        tracing::warn!(%err, path = %path, "страница не выгрузилась в CBZ");
                        failed += 1;
                        continue;
                    }
                };
                // Ошибка записи в архив ломает ZIP-поток — прерываем экспорт
                // (drop конструктора убирает временный файл).
                if let Err(err) = builder.push_page(number, &path, &bytes) {
                    tracing::warn!(%err, "не удалось записать страницу в CBZ-архив");
                    this.update(cx, |view, cx| {
                        view.set_export_error(err.user_message());
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                done += 1;
                this.update(cx, |view, cx| {
                    if let Some(progress) = view.export.as_mut() {
                        progress.done = done;
                        progress.failed = failed;
                        cx.notify();
                    }
                })
                .ok();
            }

            match builder.finish() {
                Ok(path) => {
                    this.update(cx, |view, cx| {
                        if let Some(progress) = view.export.as_mut() {
                            progress.running = false;
                            progress.path = Some(path);
                            cx.notify();
                        }
                    })
                    .ok();
                }
                Err(err) => {
                    tracing::warn!(%err, "не удалось зафиксировать CBZ-архив");
                    this.update(cx, |view, cx| {
                        view.set_export_error(err.user_message());
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// Надпись кнопки экспорта CBZ (этап 9a): чистая функция —
    /// юнит-тестируемая.
    fn export_button_label(progress: Option<&ExportProgress>) -> String {
        match progress {
            None => "Сохранить CBZ".to_string(),
            Some(p) if p.running => format!("Скачано {}/{}…", p.done, p.total),
            Some(p) if p.error.is_some() => "Сохранить CBZ (повтор)".to_string(),
            Some(p) => match p.path.as_ref() {
                Some(path) => {
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("архив.cbz");
                    if p.failed > 0 {
                        format!("Сохранено: {name} (пропущено: {})", p.failed)
                    } else {
                        format!("Сохранено: {name}")
                    }
                }
                None => "Сохранить CBZ".to_string(),
            },
        }
    }

    /// Загруженная галерея для ридера (None, если ещё не загружена или
    /// ошибка — кнопка «Читать» в этом случае не показывается).
    pub fn loaded_gallery(&self) -> Option<Gallery> {
        match &self.state {
            DetailsState::Loaded(gallery) => Some((**gallery).clone()),
            DetailsState::Loading | DetailsState::Err(_) => None,
        }
    }
}

impl Render for DetailsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let mut view = v_flex().size_full().p_4().gap_3();

        match &self.state {
            DetailsState::Loading => {
                view = view.child(div().text_sm().child("Загрузка…"));
            }
            DetailsState::Err(err) => {
                let message = err.user_message();
                view = view
                    .child(div().text_sm().text_color(palette.error).child(message))
                    .child(
                        Button::new("details-retry")
                            .label("Повторить")
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    );
            }
            DetailsState::Loaded(gallery) => {
                view = view
                    .child(div().text_lg().child(gallery.display_title().to_string()))
                    .child(div().text_sm().child(format!(
                        "ID {} · media_id {} · {} страниц",
                        gallery.id, gallery.media_id, gallery.num_pages
                    )));

                // Панель действий (этап 8a): «Читать», закладка, «Продолжить
                // со стр. N» (если в истории чтения есть запись). Данные для
                // кликов клонируются заранее — слушатели не заимствуют `self`.
                let has_pages = !gallery.pages.is_empty();
                let bookmark_title = gallery.display_title().to_string();
                let bookmark_pages = gallery.num_pages.max(gallery.pages.len() as u32);
                let bookmarked = self.bookmarked;
                let continue_page = store::last_page_for(self.id);
                let actions = h_flex().gap_2().items_center();
                let actions = if has_pages {
                    actions.child(Button::new("details-read").label("Читать").on_click(
                        cx.listener(|this, _, _, cx| {
                            // «Читать» — всегда с первой страницы: сбрасываем
                            // возможный остаток «Продолжить со стр. N».
                            this.read_from = None;
                            this.read = true;
                            cx.notify();
                        }),
                    ))
                } else {
                    actions
                };
                let actions = actions.child(
                    Button::new("details-bookmark")
                        .label(if bookmarked {
                            "★ В избранном"
                        } else {
                            "☆ В избранное"
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_bookmark(bookmark_title.clone(), bookmark_pages, cx);
                        })),
                );
                // Оффлайн-скачивание (этап 8b): все страницы прогоняются
                // через общий загрузчик — оседают в дисковом кэше.
                let actions = if has_pages {
                    let label = Self::offline_button_label(self.offline.as_ref());
                    actions.child(Button::new("details-offline").label(label).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.start_offline_download(cx);
                        }),
                    ))
                } else {
                    actions
                };
                // Экспорт CBZ (этап 9a): страницы — оригинальные байты через
                // `load_raw`, архив — в каталог загрузок.
                let actions = if has_pages {
                    let label = Self::export_button_label(self.export.as_ref());
                    actions.child(Button::new("details-export-cbz").label(label).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.start_export(cx);
                        }),
                    ))
                } else {
                    actions
                };
                let actions = if let (true, Some(page)) = (has_pages, continue_page) {
                    if page > 1 {
                        actions.child(
                            Button::new("details-continue")
                                .label(format!("Продолжить со стр. {page}"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.read_from = Some(page);
                                    this.read = true;
                                    cx.notify();
                                })),
                        )
                    } else {
                        actions
                    }
                } else {
                    actions
                };
                view = view.child(actions);

                // Ошибка экспорта CBZ (этап 9a) — под панелью действий.
                if let Some(error) = self
                    .export
                    .as_ref()
                    .and_then(|progress| progress.error.as_deref())
                {
                    view = view.child(
                        div()
                            .text_sm()
                            .text_color(palette.error)
                            .child(error.to_string()),
                    );
                }

                if !gallery.tags.is_empty() {
                    // Теги кликабельны (этап 7a): выбор тега открывает
                    // галереи с этим тегом (`GET /galleries/tagged`).
                    let tags = gallery
                        .tags
                        .iter()
                        .map(|tag| {
                            let tag = tag.clone();
                            div()
                                .cursor_pointer()
                                .id(("details-tag", tag.id))
                                .text_sm()
                                .text_color(palette.accent)
                                .child(format!("{} · {}", tag.tag_type, tag.name))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.tag_clicked = Some(tag.clone());
                                    cx.notify();
                                }))
                                .into_any_element()
                        })
                        .collect::<Vec<_>>();
                    view = view.child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().child("Теги:"))
                            .children(tags),
                    );
                }

                if gallery.pages.is_empty() {
                    view = view.child(div().text_sm().child("Страниц нет"));
                } else {
                    let pages = gallery
                        .pages
                        .iter()
                        .map(|page| {
                            div()
                                .p_2()
                                .rounded(px(6.))
                                .child(div().text_sm().child(format!(
                                    "Стр. {}: {}×{}",
                                    page.number, page.width, page.height
                                )))
                        })
                        .collect::<Vec<_>>();
                    view = view.child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().child("Страницы:"))
                            .children(pages),
                    );
                }
            }
        }

        view.child(
            Button::new("details-back")
                .label("Назад")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.back = true;
                    cx.notify();
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{DetailsView, ExportProgress, OfflineProgress};

    /// Надпись кнопки оффлайн-скачивания (этап 8b): состояния — не
    /// запускалось, выполняется (прогресс), завершено без ошибок, завершено
    /// с ошибками.
    #[test]
    fn offline_button_label_states() {
        assert_eq!(
            DetailsView::offline_button_label(None),
            "Скачать для оффлайн"
        );
        let running = OfflineProgress {
            total: 10,
            done: 3,
            failed: 0,
            running: true,
        };
        assert_eq!(
            DetailsView::offline_button_label(Some(&running)),
            "Скачано 3/10…"
        );
        let done = OfflineProgress {
            total: 10,
            done: 10,
            failed: 0,
            running: false,
        };
        assert_eq!(
            DetailsView::offline_button_label(Some(&done)),
            "Оффлайн: 10 стр."
        );
        let with_errors = OfflineProgress {
            total: 10,
            done: 8,
            failed: 2,
            running: false,
        };
        assert_eq!(
            DetailsView::offline_button_label(Some(&with_errors)),
            "Оффлайн: 8/10 (ошибок: 2)"
        );
    }

    /// Надпись кнопки экспорта CBZ (этап 9a): состояния — не запускалось,
    /// выполняется (прогресс), завершено, завершено с пропущенными, ошибка.
    #[test]
    fn export_button_label_states() {
        assert_eq!(DetailsView::export_button_label(None), "Сохранить CBZ");

        let running = ExportProgress {
            total: 10,
            done: 4,
            failed: 0,
            running: true,
            path: None,
            error: None,
        };
        assert_eq!(
            DetailsView::export_button_label(Some(&running)),
            "Скачано 4/10…"
        );

        let done = ExportProgress {
            total: 10,
            done: 10,
            failed: 0,
            running: false,
            path: Some(std::path::PathBuf::from("/downloads/gallery-1.cbz")),
            error: None,
        };
        assert_eq!(
            DetailsView::export_button_label(Some(&done)),
            "Сохранено: gallery-1.cbz"
        );

        let with_skipped = ExportProgress {
            total: 10,
            done: 8,
            failed: 2,
            running: false,
            path: Some(std::path::PathBuf::from("/downloads/gallery-1.cbz")),
            error: None,
        };
        assert_eq!(
            DetailsView::export_button_label(Some(&with_skipped)),
            "Сохранено: gallery-1.cbz (пропущено: 2)"
        );

        let failed = ExportProgress {
            total: 10,
            done: 0,
            failed: 0,
            running: false,
            path: None,
            error: Some("Не удалось сохранить архив".into()),
        };
        assert_eq!(
            DetailsView::export_button_label(Some(&failed)),
            "Сохранить CBZ (повтор)"
        );
    }
}
