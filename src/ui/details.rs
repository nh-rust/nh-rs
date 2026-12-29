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
//! В версии 1.3.0 обложка отображается вдвое крупнее. Размер превью страниц
//! переключается и сохраняется в `settings.toml`; удержание ЛКМ на превью одну
//! полсекунды открывает полноразмерный оверлей до отпускания кнопки.
//!
//! Кнопка «Назад» фиксирует [`DetailsView::back`]; AppView наблюдает за
//! сущностью и навигирует в Library (паттерн §6.2: выбор → notify → take).
//!
//! Этап 8a: переключатель локальной закладки (
//! локальное хранилище [`crate::store`]) и «Продолжить со стр. N» — если в
//! истории чтения есть запись, ридер открывается с этой страницы.
//!
//! Оффлайн-копии и загрузки принадлежат общей библиотеке [`crate::offline`].
//!
//! Этап 9a (§3, «выгрузка манги (архив или торрент)»): кнопка «Сохранить
//! CBZ» выгружает галерею в ZIP-архив страниц (оригинальные байты через
//! [`ImageLoader`](crate::images::ImageLoader)::`load_raw`, запись —
//! [`CbzBuilder`] в выбранную папку). Прогресс и
//! результат — на кнопке; ошибки отдельных страниц пропускаются.

mod account;

use crate::offline::{self, Downloads};
use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use crate::ui::scale::scaled_px;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Icon, WindowExt as _, h_flex, notification::Notification, v_flex};
use gpui_kit_assets::IconName;
use jiff::{Timestamp, tz::TimeZone};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::api::models::{Gallery, Tag, TagType};
use crate::api::{ApiError, ApiHandle};
use crate::export::{CbzBuilder, sanitize_stem};
use crate::images::ImageLoaderHandle;
use crate::settings::Settings;
use crate::store;
use crate::ui::previews::Previews;
use crate::ui::theme::current_palette;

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
    error: Option<&'static str>,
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
    account: Option<Entity<account::GalleryAccount>>,
    previews: Previews,
    /// Общий загрузчик изображений (этап 8b: оффлайн-скачивание прогоняет
    /// страницы через него — оседают в дисковом кэше).
    loader: ImageLoaderHandle,
    /// ID загружаемой галереи.
    id: u64,
    state: DetailsState,
    downloads: Entity<Downloads>,
    /// Прогресс экспорта CBZ (этап 9a); `None` — ещё не запускалось.
    export: Option<ExportProgress>,
    confirm_export: bool,
    export_dir: Option<PathBuf>,
    folder_error: bool,
    export_task: Option<Task<()>>,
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
    last_page: Option<usize>,
    resume: Option<usize>,
    /// Размер сетки превью страниц, общий для всех галерей.
    previews_large: bool,
    /// Изображение, открытое удержанием ЛКМ на превью страницы.
    full_preview: Option<Arc<RenderImage>>,
    /// Пока полная страница загружается после удержания.
    preview_loading: bool,
    /// Поколение нажатия: старые фоновые задачи не могут открыть оверлей.
    preview_generation: u64,
    /// Страница, на которой сейчас удерживается ЛКМ.
    pressed_page: Option<usize>,
    /// Удержание достигло одной секунды и подавляет обычный клик.
    hold_triggered: bool,
    hold_task: Option<Task<()>>,
}

impl DetailsView {
    pub(crate) fn window_title(&self) -> String {
        match &self.state {
            DetailsState::Loaded(gallery) => gallery.display_title().to_string(),
            DetailsState::Loading => tr("Загрузка работы"),
            DetailsState::Err(_) => tr("Ошибка загрузки работы"),
        }
    }

    /// Создаёт экран и запускает загрузку деталей галереи с указанным ID.
    ///
    /// `loader` — общий загрузчик изображений приложения (AppView создаёт
    /// один): кнопка «Скачать для оффлайн» (этап 8b) прогоняет страницы
    /// через него, они оседают в дисковом кэше.
    pub fn new(
        api: ApiHandle,
        loader: ImageLoaderHandle,
        downloads: Entity<Downloads>,
        id: u64,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&downloads, |_, _, cx| cx.notify()).detach();
        let view = Self {
            api: api.clone(),
            account: None,
            previews: Previews::new(loader.clone(), cx),
            loader,
            id,
            state: DetailsState::Loading,
            downloads,
            export: None,
            confirm_export: false,
            export_dir: None,
            folder_error: false,
            export_task: None,
            back: false,
            read: false,
            tag_clicked: None,
            key_rejected: false,
            bookmarked: store::is_bookmarked(id),
            read_from: None,
            last_page: store::last_page_for(id),
            resume: None,
            previews_large: Settings::load().details_previews_large,
            full_preview: None,
            preview_loading: false,
            preview_generation: 0,
            pressed_page: None,
            hold_triggered: false,
            hold_task: None,
        };
        view.fetch(cx);
        view
    }

    /// Подключает аккаунтную часть отдельно от локального чтения и закладок.
    pub(crate) fn connect_account(&mut self, key: secrecy::SecretString, cx: &mut Context<Self>) {
        let account = cx.new(|cx| {
            account::GalleryAccount::new(
                self.api.clone(),
                key,
                self.id,
                self.loader.network().clone(),
                cx,
            )
        });
        cx.observe(&account, |_, _, cx| cx.notify()).detach();
        self.account = Some(account);
    }

    /// Перечитывает состояние, когда детали восстанавливаются из истории навигации.
    pub(crate) fn refresh_account(&mut self, cx: &mut Context<Self>) {
        #[cfg(feature = "local-web")]
        {
            self.last_page = store::last_page_for(self.id).or(self.last_page);
            self.sync_web_bookmark(cx);
        }
        if let Some(account) = &self.account {
            account.update(cx, |view, cx| view.refresh_favorite(cx));
        }
    }

    /// Запрос с полки: открыть ридер, когда детали станут доступны.
    pub(crate) fn resume_after_load(&mut self, page: usize) {
        self.resume = Some(page);
    }

    /// Обновляет позицию без ожидания записи истории на диск.
    pub(crate) fn set_last_page(&mut self, page: usize) {
        self.last_page = Some(page);
    }

    /// Refresh the displayed bookmark after a change made through local access.
    #[cfg(feature = "local-web")]
    pub(crate) fn sync_web_bookmark(&mut self, cx: &mut Context<Self>) {
        self.bookmarked = store::is_bookmarked(self.id);
        cx.notify();
    }

    /// Update the resume button when a web reader saves progress for this work.
    #[cfg(feature = "local-web")]
    pub(crate) fn sync_web_progress(
        &mut self,
        entry: &store::HistoryEntry,
        cx: &mut Context<Self>,
    ) {
        if entry.id == self.id {
            self.set_last_page(entry.last_page);
            cx.notify();
        }
    }

    /// Запускает (или перезапускает) загрузку деталей.
    fn fetch(&self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let id = self.id;
        let downloads = self.downloads.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let local = downloads.read_with(cx, |d, _| d.gallery(id).cloned());
            let result = match local {
                Some(gallery) => Ok(gallery),
                None => api.gallery(id).await,
            };
            match result {
                Ok(gallery) => {
                    this.update(cx, |view, cx| {
                        if let Some(page) = view.resume.take().filter(|_| !gallery.pages.is_empty())
                        {
                            view.read_from = Some(page.clamp(1, gallery.pages.len()));
                            view.read = true;
                        }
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
        let DetailsState::Loaded(gallery) = &self.state else {
            return;
        };
        match store::toggle_bookmark(
            self.id,
            &title,
            num_pages,
            gallery.preview_path(),
            gallery.tags.clone(),
            true,
        ) {
            Ok(bookmarked) => self.bookmarked = bookmarked,
            Err(err) => {
                tracing::warn!(%err, "не удалось переключить закладку");
            }
        }
        cx.notify();
    }

    /// Фиксирует ошибку экспорта CBZ в состоянии экрана (этап 9a).
    fn set_export_error(&mut self, message: &'static str) {
        if let Some(progress) = self.export.as_mut() {
            progress.running = false;
            progress.error = Some(message);
        }
    }

    fn export_path(&self) -> Option<PathBuf> {
        let DetailsState::Loaded(gallery) = &self.state else {
            return None;
        };
        let stem = sanitize_stem(gallery.display_title(), gallery.id);
        Some(self.export_dir.as_ref()?.join(format!("{stem}.cbz")))
    }

    fn request_export(&mut self, cx: &mut Context<Self>) {
        if self.export.as_ref().is_some_and(|p| p.running) || self.confirm_export {
            return;
        }
        let settings = Settings::load();
        self.export_dir = settings.export_folder().filter(|dir| dir.is_absolute());
        self.folder_error = false;
        self.export = None;
        // Даже при автоматическом сохранении замена существующего архива требует согласия.
        if settings.export_skip_prompt
            && self.export_dir.as_ref().is_some_and(|dir| dir.is_dir())
            && self.export_path().is_some_and(|path| !path.exists())
        {
            self.start_export(cx);
        } else {
            self.confirm_export = true;
            cx.notify();
        }
    }

    /// Экспорт начинается только после выбора папки и подтверждения либо явного разрешения в настройках.
    fn start_export(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.export_dir.clone() else {
            return;
        };
        self.confirm_export = false;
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
        let stem = sanitize_stem(gallery.display_title(), gallery.id);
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
        self.export_task = Some(cx.spawn(
            async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let mut builder = match CbzBuilder::create(&dir, &stem) {
                    Ok(builder) => builder,
                    Err(err) => {
                        this.update(cx, |view, cx| {
                            view.set_export_error(err.user_message_key());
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
                            view.set_export_error(err.user_message_key());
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

                if done == 0 {
                    let _ = this.update(cx, |view, cx| {
                        view.set_export_error("Не удалось скачать страницы. Архив не сохранён.");
                        cx.notify();
                    });
                    return;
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
                            view.set_export_error(err.user_message_key());
                            cx.notify();
                        })
                        .ok();
                    }
                }
            },
        ));
    }

    /// Надпись кнопки экспорта CBZ (этап 9a): чистая функция —
    /// юнит-тестируемая.
    fn export_button_label(progress: Option<&ExportProgress>) -> String {
        match progress {
            None => tr("Сохранить CBZ"),
            Some(p) if p.running => {
                tr_format!("Скачано {}/{}…", "Downloaded {}/{}…", p.done, p.total)
            }
            Some(p) if p.error.is_some() => tr("Сохранить CBZ (повтор)"),
            Some(p) => match p.path.as_ref() {
                Some(path) => {
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or_else(|| tr_static("архив.cbz"));
                    if p.failed > 0 {
                        tr_format!(
                            "Сохранено: {name} (пропущено: {})",
                            "Saved: {name} (skipped: {})",
                            p.failed
                        )
                    } else {
                        tr_format!("Сохранено: {name}", "Saved: {name}")
                    }
                }
                None => tr("Сохранить CBZ"),
            },
        }
    }

    /// Загруженная галерея для ридера (None, если ещё не загружена или
    /// ошибка — кнопка «Читать» в этом случае не показывается).
    pub fn loaded_gallery(&self) -> Option<&Gallery> {
        match &self.state {
            DetailsState::Loaded(gallery) => Some(gallery),
            DetailsState::Loading | DetailsState::Err(_) => None,
        }
    }

    fn toggle_preview_size(&mut self, cx: &mut Context<Self>) {
        self.previews_large = !self.previews_large;
        if let Err(err) = Settings::save_details_preview_size(self.previews_large) {
            tracing::warn!(%err, "не удалось сохранить размер превью страниц");
        }
        cx.notify();
    }

    fn start_page_press(&mut self, index: usize, path: String, cx: &mut Context<Self>) {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        let generation = self.preview_generation;
        self.pressed_page = Some(index);
        self.hold_triggered = false;
        self.preview_loading = false;
        self.full_preview = None;
        let loader = self.loader.clone();
        self.hold_task = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let should_load = this
                    .update(cx, |view, cx| {
                        if view.preview_generation != generation || view.pressed_page != Some(index)
                        {
                            return false;
                        }
                        view.hold_triggered = true;
                        view.preview_loading = true;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !should_load {
                    return;
                }
                let result = cx
                    .background_executor()
                    .spawn(async_compat::Compat::new(async move {
                        loader.load_full(&path).await
                    }))
                    .await;
                this.update(cx, |view, cx| {
                    if view.preview_generation == generation && view.pressed_page == Some(index) {
                        view.preview_loading = false;
                        view.full_preview = result.ok().map(|image| image.image.clone());
                        cx.notify();
                    }
                })
                .ok();
            }),
        );
    }

    fn finish_page_press(&mut self, cx: &mut Context<Self>) -> bool {
        self.hold_task = None;
        let was_pressed = self.pressed_page.take().is_some();
        let should_open_reader = was_pressed && !self.hold_triggered;
        self.preview_generation = self.preview_generation.wrapping_add(1);
        self.hold_triggered = false;
        self.preview_loading = false;
        self.full_preview = None;
        cx.notify();
        should_open_reader
    }

    fn page_press_release(
        this: &mut DetailsView,
        index: usize,
        cx: &mut Context<DetailsView>,
    ) -> bool {
        if this.pressed_page != Some(index) {
            return false;
        }
        this.finish_page_press(cx)
    }

    fn preview_overlay(&self, window: &Window, cx: &App) -> Option<Div> {
        self.pressed_page?;
        let palette = current_palette(cx);
        let mut overlay = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(palette.background.opacity(0.94));
        if let Some(image) = &self.full_preview {
            let image_for_canvas = image.clone();
            overlay = overlay.child(
                canvas(
                    move |_, _, _| Some(image_for_canvas.clone()),
                    |bounds, image, window, _| {
                        if let Some(image) = image {
                            let fitted = ObjectFit::Contain.get_bounds(bounds, image.size(0));
                            let _ = window.paint_image(
                                bounds,
                                fitted,
                                Corners::default(),
                                image,
                                0,
                                false,
                            );
                        }
                    },
                )
                .size_full(),
            );
        } else {
            overlay = overlay.child(div().text_sm().child(tr_static(if self.preview_loading {
                "Загрузка страницы…"
            } else {
                "Подержите ЛКМ ещё немного…"
            })));
        }
        let _ = window;
        Some(overlay)
    }

    fn tag_rows(tags: &[Tag], cx: &mut Context<Self>) -> Vec<Div> {
        TagType::GALLERY_ORDER
            .into_iter()
            .filter_map(|kind| {
                let label = match kind {
                    TagType::Artist => return None,
                    TagType::Group => "Группа:",
                    TagType::Parody => "Пародия:",
                    TagType::Character => "Персонажи:",
                    TagType::Tag => "Теги:",
                    TagType::Category => "Категория:",
                    TagType::Language => "Язык:",
                };
                let tags = tags
                    .iter()
                    .filter(|tag| tag.tag_type == kind.as_str() && !tag.name.trim().is_empty())
                    .collect::<Vec<_>>();
                if tags.is_empty() {
                    return None;
                }
                let count = tags.len();
                Some(
                    h_flex()
                        .flex_wrap()
                        .gap_x_1()
                        .gap_y_1()
                        .text_sm()
                        .child(tr(label))
                        .children(tags.into_iter().enumerate().map(|(index, tag)| {
                            h_flex()
                                .min_w_0()
                                .max_w_full()
                                .child(super::artists::tag_link(
                                    tag.clone(),
                                    |view: &mut Self, tag| view.tag_clicked = Some(tag),
                                    cx,
                                ))
                                .when(index + 1 < count, |el| el.child(tr(",")))
                        })),
                )
            })
            .collect()
    }

    /// Update the account favorite control after a browser changes this gallery.
    #[cfg(feature = "local-web")]
    pub(crate) fn sync_web_favorite(&self, id: u64, cx: &mut Context<Self>) {
        if self.id == id
            && let Some(account) = &self.account
        {
            account.update(cx, |view, cx| view.refresh_favorite(cx));
        }
    }
}

fn gallery_url(id: u64) -> String {
    format!("https://nhentai.net/g/{id}/")
}

/// Смещение определяется на момент публикации, включая сезонный перевод часов.
fn publication_time(timestamp: i64, zone: Option<&TimeZone>) -> Option<String> {
    let timestamp = Timestamp::from_second(timestamp).ok()?;
    Some(
        timestamp
            .to_zoned_datetime(zone.cloned().unwrap_or(TimeZone::UTC))
            .strftime("%Y-%m-%d %H:%M:%S (UTC%:z)")
            .to_string(),
    )
}

fn compact_actions(window: &Window, cx: &App) -> bool {
    super::shelf::content_width(window, cx) < scaled_px(752., cx)
}

fn action_button(
    id: &'static str,
    icon: impl Into<Icon>,
    label: impl Into<SharedString>,
    compact: bool,
) -> Button {
    let button = Button::new(id).icon(icon.into()).max_w_full();
    let label = label.into();
    if compact {
        // The tooltip also supplies the accessible name for an icon-only button.
        button.tooltip(label)
    } else {
        button.label(label)
    }
}

impl Render for DetailsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let padding = scaled_px(16., cx);
        let width = (super::shelf::content_width(window, cx) - padding * 2.).max(px(1.));
        let compact = compact_actions(window, cx);
        let mut view = v_flex().w_full().p(padding).gap_3();

        match &self.state {
            DetailsState::Loading => {
                view = view.child(div().text_sm().child(tr("Загрузка…")));
            }
            DetailsState::Err(err) => {
                let message = err.user_message();
                view = view
                    .child(div().text_sm().text_color(palette.error).child(message))
                    .child(
                        action_button(
                            "details-retry",
                            IconName::RefreshCw,
                            tr("Повторить"),
                            compact,
                        )
                        .self_start()
                        .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    );
            }
            DetailsState::Loaded(gallery) => {
                let downloads = self.downloads.read(cx);
                let id = gallery.id;
                let local = downloads.gallery(id).is_some();
                let running = downloads.running.get(&id).copied();
                let busy = downloads.clearing
                    || downloads.loading
                    || running.is_some()
                    || downloads.deleting.contains(&id);
                let failure = downloads.failed.contains(&id);
                let delete_error = downloads.delete_error == Some(id);
                let artists = gallery.artists();
                let published = gallery.upload_date.and_then(|timestamp| {
                    publication_time(timestamp, TimeZone::try_system().ok().as_ref())
                });
                let cover = gallery.cover.as_ref().or(gallery.thumbnail.as_ref());
                let local_cover = local.then(|| offline::thumb(id, 0));
                let cover_width = scaled_px(272., cx).min(width);
                let stack = width < cover_width + scaled_px(256., cx);
                view = view.child(
                    h_flex()
                        .items_start()
                        .w_full()
                        .when(stack, |el| el.flex_col())
                        .gap_4()
                        .child(
                            self.previews.render(
                                local_cover
                                    .as_deref()
                                    .or_else(|| cover.map(|image| image.path.as_str())),
                                cover_width,
                                cover_width * (384. / 272.),
                                cx,
                            ),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .when(stack, |el| el.w_full().flex_none())
                                .gap_2()
                                .child(
                                    div()
                                        .text_xl()
                                        .font_weight(FontWeight::BOLD)
                                        .child(gallery.display_title().to_string()),
                                )
                                .when(!artists.is_empty(), |el| {
                                    el.child(super::artists::links(
                                        artists,
                                        true,
                                        |view, tag| view.tag_clicked = Some(tag),
                                        cx,
                                    ))
                                })
                                .children(Self::tag_rows(&gallery.tags, cx))
                                .child(div().text_sm().child(tr_format!(
                                    "ID {} · {} страниц",
                                    "ID {} · Pages: {}",
                                    gallery.id,
                                    gallery.num_pages.max(gallery.pages.len() as u32),
                                )))
                                .child(div().text_sm().text_color(palette.text_secondary).child(
                                    tr_format!(
                                            "Опубликовано на сайте: {}",
                                            "Published on nhentai: {}",
                                            published
                                                .as_deref()
                                                .unwrap_or_else(|| tr_static("дата не указана"))
                                        ),
                                )),
                        ),
                );

                // Панель действий (этап 8a): «Читать», закладка, «Продолжить
                // со стр. N» (если в истории чтения есть запись). Данные для
                // кликов клонируются заранее — слушатели не заимствуют `self`.
                let has_pages = !gallery.pages.is_empty();
                let bookmark_title = gallery.display_title().to_string();
                let bookmark_pages = gallery.num_pages.max(gallery.pages.len() as u32);
                let bookmarked = self.bookmarked;
                let continue_page = self.last_page;
                let actions = h_flex().w_full().gap_2().flex_wrap();
                let actions = if has_pages {
                    actions.child(
                        action_button("details-read", IconName::BookOpen, tr("Читать"), compact)
                            .primary()
                            .on_click(cx.listener(|this, _, _, cx| {
                                // «Читать» — всегда с первой страницы: сбрасываем
                                // возможный остаток «Продолжить со стр. N».
                                this.read_from = None;
                                this.read = true;
                                cx.notify();
                            })),
                    )
                } else {
                    actions
                };
                let actions = actions.child(
                    action_button(
                        "details-bookmark",
                        if bookmarked {
                            IconName::BookmarkCheck
                        } else {
                            IconName::Bookmark
                        },
                        tr_static(if bookmarked {
                            "В локальных закладках"
                        } else {
                            "В локальные закладки"
                        }),
                        compact,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_bookmark(bookmark_title.clone(), bookmark_pages, cx);
                    })),
                );
                let actions = actions
                    .when_some(self.account.clone(), |row, account| {
                        row.child(account.read(cx).favorite_button(&account, compact, cx))
                    })
                    .child(
                        action_button(
                            "details-copy-link",
                            IconName::Copy,
                            tr("Скопировать ссылку"),
                            compact,
                        )
                        .on_click(move |_, window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(gallery_url(id)));
                            window.push_notification(
                                Notification::success(tr("Ссылка скопирована")),
                                cx,
                            );
                        }),
                    )
                    .child(
                        action_button(
                            "details-open-browser",
                            IconName::ExternalLink,
                            tr("Открыть в браузере"),
                            compact,
                        )
                        .on_click(move |_, _, cx| cx.open_url(&gallery_url(id))),
                    );
                let (preview_icon, preview_label) = if self.previews_large {
                    (IconName::ZoomOut, "Уменьшить превью страниц")
                } else {
                    (IconName::ZoomIn, "Увеличить превью страниц")
                };
                let actions = actions.child(
                    action_button(
                        "details-preview-size",
                        preview_icon,
                        tr(preview_label),
                        compact,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_preview_size(cx))),
                );
                let actions = if local {
                    actions.child(
                        h_flex()
                            .gap_1()
                            .flex_wrap()
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(palette.surface)
                                    .text_sm()
                                    .text_color(palette.success)
                                    .child(tr_format!(
                                        "Оффлайн: {} стр.",
                                        "Offline: {} pp.",
                                        gallery.pages.len()
                                    )),
                            )
                            .child(
                                action_button(
                                    "delete-offline",
                                    IconName::Trash,
                                    tr("Удалить"),
                                    compact,
                                )
                                .disabled(busy)
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        Downloads::confirm_remove(&this.downloads, id, window, cx);
                                    },
                                )),
                            ),
                    )
                } else if has_pages {
                    let label = match running {
                        Some(n) => {
                            tr_format!("Скачано {n}/{}…", "Downloaded {n}/{}…", gallery.pages.len())
                        }
                        None if failure => tr("Повторить скачивание"),
                        None => tr("Скачать для оффлайн"),
                    };
                    actions.child(
                        action_button("details-offline", IconName::Download, label, compact)
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let DetailsState::Loaded(gallery) = &this.state {
                                    this.downloads.update(cx, |d, cx| d.start(gallery, cx));
                                }
                            })),
                    )
                } else {
                    actions
                };
                if failure || delete_error {
                    view = view
                        .child(div().text_sm().text_color(palette.error).child(tr_static(if failure {
                        "Не удалось сохранить все страницы. Проверьте соединение и свободное место."
                    } else {
                        "Не удалось удалить оффлайн-копию."
                    })));
                }
                // Экспорт CBZ (этап 9a): страницы — оригинальные байты через
                // `load_raw`, архив — в выбранную папку.
                let actions = if has_pages {
                    actions.child(
                        action_button(
                            "details-export-cbz",
                            IconName::FileArchive,
                            Self::export_button_label(self.export.as_ref()),
                            compact,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.request_export(cx))),
                    )
                } else {
                    actions
                };
                let actions = if let (true, Some(page)) = (has_pages, continue_page) {
                    if page > 1 {
                        actions.child(
                            action_button(
                                "details-continue",
                                IconName::BookOpenCheck,
                                tr_format!(
                                    "Продолжить со стр. {page}",
                                    "Continue from page {page}"
                                ),
                                compact,
                            )
                            .primary()
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.read_from = Some(page);
                                    this.read = true;
                                    cx.notify();
                                },
                            )),
                        )
                    } else {
                        actions
                    }
                } else {
                    actions
                };
                view = view.child(actions);

                if self.confirm_export {
                    let path = self.export_path();
                    let replace = path.as_ref().is_some_and(|path| path.exists());
                    let destination = path.as_ref().map_or_else(
                        || tr("Выберите папку для архива"),
                        |p| p.display().to_string(),
                    );
                    view = view.child(
                        v_flex()
                            .p_3()
                            .gap_2()
                            .bg(palette.surface)
                            .rounded_lg()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr("Куда сохранить работу?")),
                            )
                            .child(div().text_sm().child(destination))
                            .when(self.folder_error, |e| {
                                e.child(
                                    div()
                                        .text_color(palette.error)
                                        .child(tr("Не удалось открыть выбор папки.")),
                                )
                            })
                            .when(replace, |e| {
                                e.child(
                                    div()
                                        .text_sm()
                                        .text_color(palette.error)
                                        .child(tr("Архив уже существует. Заменить его?")),
                                )
                            })
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .child(
                                        action_button(
                                            "cbz-folder",
                                            IconName::FolderOpen,
                                            tr("Выбрать папку…"),
                                            compact,
                                        )
                                        .on_click(
                                            cx.listener(|_, _, _, cx| {
                                                super::settings::choose_folder(
                                                    cx,
                                                    |this, dir, cx| {
                                                        this.folder_error = dir.is_none();
                                                        if dir.is_some() {
                                                            this.export_dir = dir;
                                                        }
                                                        cx.notify();
                                                    },
                                                );
                                            }),
                                        ),
                                    )
                                    .when(path.is_some(), |el| {
                                        el.child(
                                            action_button(
                                                "cbz-save",
                                                if replace {
                                                    IconName::Replace
                                                } else {
                                                    IconName::Save
                                                },
                                                tr_static(if replace {
                                                    "Заменить"
                                                } else {
                                                    "Сохранить"
                                                }),
                                                compact,
                                            )
                                            .primary()
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.start_export(cx)),
                                            ),
                                        )
                                    })
                                    .child(
                                        action_button(
                                            "cbz-cancel",
                                            IconName::X,
                                            tr("Отмена"),
                                            compact,
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.confirm_export = false;
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    );
                } else if let Some(progress) = &self.export {
                    if let Some(path) = &progress.path {
                        view = view.child(
                            div()
                                .text_sm()
                                .text_color(palette.success)
                                .child(tr_format!("Сохранено: {}", "Saved: {}", path.display())),
                        );
                    } else if progress.running
                        && let Some(path) = self.export_path()
                    {
                        if compact {
                            view = view.child(
                                div()
                                    .text_sm()
                                    .child(Self::export_button_label(Some(progress))),
                            );
                        }
                        view = view.child(div().text_sm().child(tr_format!(
                            "Сохранение: {}",
                            "Saving: {}",
                            path.display()
                        )));
                    }
                }
                // Ошибка экспорта CBZ (этап 9a) — под панелью действий.
                if let Some(error) = self.export.as_ref().and_then(|progress| progress.error) {
                    view = view.child(
                        div()
                            .text_sm()
                            .text_color(palette.error)
                            .child(tr_static(error)),
                    );
                }

                if gallery.pages.is_empty() {
                    view = view.child(div().text_sm().child(tr("Страниц нет")));
                } else {
                    let thumbnail_size = if self.previews_large { 200. } else { 100. };
                    let gap = scaled_px(8., cx);
                    let cell_padding = scaled_px(4., cx);
                    let (columns, cell_width) = super::shelf::grid_geometry(
                        width,
                        gap,
                        scaled_px(thumbnail_size, cx) + cell_padding * 2.,
                        u16::MAX as usize,
                    );
                    let thumbnail_width = (cell_width - cell_padding * 2.).max(px(1.));
                    let pages = gallery.pages.iter().enumerate().map(|(index, page)| {
                        let label = tr_format!("Стр. {}", "Page {}", page.number);
                        let page_path = page.path.clone();
                        v_flex()
                            .id(("details-page", index))
                            .items_center()
                            .p(cell_padding)
                            .w_full()
                            .min_w_0()
                            .rounded_sm()
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(tr_format!(
                                "Открыть страницу {}",
                                "Open page {}",
                                page.number
                            ))
                            .hover(|el| el.bg(palette.elevated))
                            .child(
                                self.previews.render(
                                    if local {
                                        Some(offline::thumb(id, index))
                                    } else {
                                        page.thumbnail.clone()
                                    }
                                    .as_deref(),
                                    thumbnail_width,
                                    thumbnail_width * 1.4,
                                    cx,
                                ),
                            )
                            .child(div().text_sm().child(label))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.start_page_press(index, page_path.clone(), cx);
                                }),
                            )
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if Self::page_press_release(this, index, cx) {
                                        this.read_from = Some(index + 1);
                                        this.read = true;
                                        cx.notify();
                                    }
                                }),
                            )
                            .on_mouse_up_out(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    let _ = Self::page_press_release(this, index, cx);
                                }),
                            )
                    });
                    view = view.child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().child(tr("Страницы:")))
                            .child(
                                div()
                                    .w_full()
                                    .grid()
                                    .grid_cols(columns as u16)
                                    .items_start()
                                    .gap(gap)
                                    .children(pages),
                            ),
                    );
                }
            }
        }

        if let Some(account) = self
            .account
            .clone()
            .filter(|_| self.loaded_gallery().is_some())
        {
            view = view.child(account);
        }
        let overlay = self.preview_overlay(window, cx);
        v_flex()
            .size_full()
            .relative()
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.hold_triggered {
                        this.finish_page_press(cx);
                    }
                }),
            )
            .child(super::components::screen_header().child(
                action_button("details-back", IconName::ArrowLeft, tr("Назад"), compact).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    }),
                ),
            ))
            .child(
                div()
                    .id("details-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(view),
            )
            .when_some(overlay, |root, overlay| root.child(overlay))
    }
}

#[cfg(test)]
mod tests {
    use super::{DetailsView, ExportProgress, publication_time};
    use jiff::tz::{Offset, TimeZone};

    #[test]
    fn gallery_link_uses_the_public_id() {
        assert_eq!(super::gallery_url(42), "https://nhentai.net/g/42/");
    }

    #[test]
    fn publication_time_uses_local_date_and_offset() {
        let east = TimeZone::fixed(Offset::constant(3));
        let west = TimeZone::fixed(Offset::from_seconds(-3 * 3600 - 30 * 60).unwrap());
        assert_eq!(
            publication_time(1_709_251_199, Some(&east)).as_deref(),
            Some("2024-03-01 02:59:59 (UTC+03:00)")
        );
        assert_eq!(
            publication_time(1_709_251_200, Some(&west)).as_deref(),
            Some("2024-02-29 20:30:00 (UTC-03:30)")
        );
        assert_eq!(
            publication_time(i64::MAX, TimeZone::try_system().ok().as_ref()),
            None
        );
    }

    #[test]
    fn publication_time_crosses_the_epoch_and_keeps_numeric_format() {
        let zone = TimeZone::fixed(Offset::from_seconds(5 * 3600 + 45 * 60).unwrap());
        for (ts, expected) in [
            (-1, "1970-01-01 05:44:59 (UTC+05:45)"),
            (0, "1970-01-01 05:45:00 (UTC+05:45)"),
            (2_147_483_648, "2038-01-19 08:59:08 (UTC+05:45)"),
        ] {
            assert_eq!(publication_time(ts, Some(&zone)).as_deref(), Some(expected));
        }
        assert_eq!(publication_time(i64::MIN, Some(&zone)), None);
    }

    #[test]
    fn publication_time_falls_back_to_utc_and_hides_unrepresentable_dates() {
        assert_eq!(
            publication_time(0, None).as_deref(),
            Some("1970-01-01 00:00:00 (UTC+00:00)")
        );
        assert_eq!(
            publication_time(253_402_300_800, Some(&TimeZone::UTC)),
            None
        );
    }

    #[test]
    fn publication_time_follows_historical_zone_rules() {
        for (name, timestamp, expected) in [
            ("UTC", 1_709_251_199, "2024-02-29 23:59:59 (UTC+00:00)"),
            (
                "Asia/Kathmandu",
                2_147_483_648,
                "2038-01-19 08:59:08 (UTC+05:45)",
            ),
            (
                "America/St_Johns",
                1_709_251_200,
                "2024-02-29 20:30:00 (UTC-03:30)",
            ),
            (
                "Europe/Berlin",
                1_711_846_799,
                "2024-03-31 01:59:59 (UTC+01:00)",
            ),
            (
                "Europe/Berlin",
                1_711_846_800,
                "2024-03-31 03:00:00 (UTC+02:00)",
            ),
            (
                "Europe/Berlin",
                1_729_990_799,
                "2024-10-27 02:59:59 (UTC+02:00)",
            ),
            (
                "Europe/Berlin",
                1_729_990_800,
                "2024-10-27 02:00:00 (UTC+01:00)",
            ),
            (
                "Pacific/Kiritimati",
                4_102_444_800,
                "2100-01-01 14:00:00 (UTC+14:00)",
            ),
        ] {
            let zone = TimeZone::get(name).unwrap();
            assert_eq!(
                publication_time(timestamp, Some(&zone)).as_deref(),
                Some(expected),
                "{name} at {timestamp}"
            );
        }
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
            error: Some("Не удалось сохранить архив"),
        };
        assert_eq!(
            DetailsView::export_button_label(Some(&failed)),
            "Сохранить CBZ (повтор)"
        );
    }
}
