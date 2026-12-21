//! nh-rs — desktop manga viewer for the nhentai API (Rust + GPUI).
//!
//! Этап 5: ридер и кэш изображений (§8 `AGENTS.md`). Экраны (§3):
//! - Onboarding (§6/§6.2): ввод API-ключа, проверка `GET /user/profile`,
//!   выбор хранилища при ошибке keyring;
//! - Library: каталог (`GET /galleries`) и поиск (`GET /search`) через
//!   [`MangaApi`](crate::api::MangaApi) с серверной пагинацией;
//! - Details: страница тайтла (`GET /galleries/{id}`) и вход в ридер;
//! - Reader: чтение галереи — страницы грузятся [`ImageLoader`]
//!   (кэш память → диск → сеть, ротация зеркал i1–i4), виртуализированный
//!   список с плейсхолдерами нужной высоты и предзагрузкой (§8).
//!
//! [`MangaApi`](crate::api::MangaApi) — трейт (§5): UI зависит от трейта,
//! а не от reqwest.
//! Реализация выбирается при старте: `NH_RS_MOCK_API=1` → `MockMangaApi`,
//! иначе `NhentaiClient` (базовый URL можно переопределить через
//! `NH_RS_API_BASE_URL`). Зеркала изображений — `NH_RS_IMAGE_HOSTS`.
//!
//! Навигация: Onboarding → Library → Details → Reader → Details → Library.
//! Состояние экранов — entities; переходы через `cx.observe` + `entity.update`
//! (раздел 7).
#![allow(dead_code)] // Этапы 3–10: код добавляется наперёд и подключается по этапам.

use std::sync::Arc;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Root;
use gpui_component::button::Button;

mod api;
mod images;
mod secrets;
mod settings;
mod ui;

use crate::api::ApiHandle;
use crate::api::client::NhentaiClient;
use crate::api::mock::MockMangaApi;
use crate::api::models::{Gallery, GalleryListItem};
use crate::images::{DEFAULT_MEMORY_LIMIT_BYTES, ImageLoader, ImageLoaderHandle};
use crate::settings::{SecretBackend, Settings};
use crate::ui::details::DetailsView;
use crate::ui::library::LibraryView;
use crate::ui::onboarding::{OnboardingOutcome, OnboardingView, StorageChoiceView};
use crate::ui::reader::ReaderView;

/// Корневой вид приложения: переключает экраны приложения.
struct AppView {
    /// API-слой (реальный клиент или мок — см. [`build_api`]).
    api: ApiHandle,
    /// Загрузчик изображений ридера: один на приложение (§8: кэш общий).
    loader: ImageLoaderHandle,
    /// Эффективный бэкенд хранения ключа (см. [`effective_backend`]).
    backend: SecretBackend,
    screen: Screen,
    onboarding: Entity<OnboardingView>,
    storage_choice: Entity<StorageChoiceView>,
    /// Экран каталога (создаётся при первом показе, окно нужно ListState).
    library: Option<Entity<LibraryView>>,
    /// Экран деталей (создаётся при открытии галереи).
    details: Option<Entity<DetailsView>>,
    /// Экран ридера (создаётся при открытии «Читать», этап 5).
    reader: Option<Entity<ReaderView>>,
}

/// Экраны приложения (этапы 2–5).
enum Screen {
    /// Ввод API-ключа.
    Onboarding,
    /// Выбор хранилища при ошибке keyring (§6.2).
    StorageChoice,
    /// Каталог галерей (этап 3).
    Library,
    /// Страница тайтла (этап 3).
    Details,
    /// Чтение галереи (этап 5).
    Reader,
}

impl AppView {
    fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let api = build_api();
        let backend = effective_backend(settings.secret_backend);
        let onboarding = cx.new(|cx| OnboardingView::new(cx, api.clone(), backend));
        let storage_choice = cx.new(|_cx| StorageChoiceView::new());

        // Onboarding сообщил «хранилище недоступно» → экран выбора (§6.2).
        cx.observe(&onboarding, Self::on_onboarding_notify).detach();
        // Выбор хранилища зафиксирован → применить (§6.2: settings.toml + бэкенд).
        cx.observe(&storage_choice, Self::on_storage_choice_notify)
            .detach();

        Self {
            api,
            loader: Arc::new(ImageLoader::new(DEFAULT_MEMORY_LIMIT_BYTES)),
            backend,
            screen: Screen::Onboarding,
            onboarding,
            storage_choice,
            library: None,
            details: None,
            reader: None,
        }
    }

    fn on_onboarding_notify(
        this: &mut AppView,
        _entity: Entity<OnboardingView>,
        cx: &mut Context<AppView>,
    ) {
        if this.onboarding.read(cx).outcome() == Some(OnboardingOutcome::StorageUnavailable) {
            this.screen = Screen::StorageChoice;
            cx.notify();
        } else if this.onboarding.read(cx).outcome() == Some(OnboardingOutcome::KeySaved) {
            // Ключ сохранён → каталог (этап 3).
            this.screen = Screen::Library;
            cx.notify();
        }
    }

    fn on_storage_choice_notify(
        this: &mut AppView,
        _entity: Entity<StorageChoiceView>,
        cx: &mut Context<AppView>,
    ) {
        if let Some(backend) = this.storage_choice.update(cx, |view, _| view.choice.take()) {
            this.apply_backend(backend, cx);
        }
    }

    /// Применяет выбор хранилища: пишет `secret_backend` в `settings.toml`
    /// и пересоздаёт Onboarding с новым бэкендом (§6.2). API не меняется —
    /// бэкенд влияет только на хранение ключа.
    fn apply_backend(&mut self, backend: SecretBackend, cx: &mut Context<Self>) {
        let mut settings = Settings::load();
        settings.secret_backend = backend;
        if let Err(err) = settings.save() {
            tracing::warn!(%err, "не удалось записать settings.toml — выбор не переживёт перезапуск");
        }

        self.backend = effective_backend(backend);
        self.onboarding = cx.new(|cx| OnboardingView::new(cx, self.api.clone(), self.backend));
        // Наблюдатель старого экрана отвязался вместе с сущностью;
        // подписываемся на новый.
        cx.observe(&self.onboarding, Self::on_onboarding_notify)
            .detach();

        self.screen = Screen::Onboarding;
        cx.notify();
    }

    /// Открывает галерею (экран Details, этап 4: детали грузятся самим
    /// экраном через `GET /galleries/{id}`).
    fn open_gallery(&mut self, item: GalleryListItem, cx: &mut Context<Self>) {
        let details = cx.new(|cx| DetailsView::new(self.api.clone(), item.id, cx));
        // «Назад» на экране деталей → notify → возвращаемся в Library.
        cx.observe(&details, Self::on_details_notify).detach();
        self.details = Some(details);
        self.screen = Screen::Details;
        cx.notify();
    }

    /// Details сообщил «Назад» → экран Library; «Читать» → экран Reader
    /// (этап 5). Сущность Details сохраняется: возврат из ридера — обратно
    /// на неё (состояние галереи не сбрасывается).
    fn on_details_notify(
        this: &mut AppView,
        entity: Entity<DetailsView>,
        cx: &mut Context<AppView>,
    ) {
        if entity.read(cx).back_requested() {
            entity.update(cx, |view, _| {
                view.take_back();
            });
            this.screen = Screen::Library;
            cx.notify();
            return;
        }
        if entity.read(cx).read_requested() {
            entity.update(cx, |view, _| {
                view.take_read();
            });
            if let Some(gallery) = entity.read(cx).loaded_gallery() {
                this.open_reader(gallery, cx);
            } else {
                tracing::warn!("«Читать» без загруженной галереи — пропущено");
            }
        }
    }

    /// Открывает ридер (экран Reader, этап 5): страницы загруженной
    /// галереи. [`ImageLoaderHandle`] общий — кэш страниц переживает
    /// переходы между галереями.
    fn open_reader(&mut self, gallery: Gallery, cx: &mut Context<Self>) {
        let loader = self.loader.clone();
        let reader = cx.new(|cx| ReaderView::new(gallery, loader, cx));
        // «Назад» в ридере → notify → возвращаемся на Details (сущность
        // ридера сбрасываем: список страниц при следующем открытии
        // перечитывается из кэша загрузчика).
        cx.observe(&reader, Self::on_reader_notify).detach();
        self.reader = Some(reader);
        self.screen = Screen::Reader;
        cx.notify();
    }

    /// Reader сообщил «Назад» → экран Details.
    fn on_reader_notify(this: &mut AppView, entity: Entity<ReaderView>, cx: &mut Context<AppView>) {
        if entity.read(cx).back_requested() {
            entity.update(cx, |view, _| {
                view.take_back();
            });
            this.reader = None;
            this.screen = Screen::Details;
            cx.notify();
        }
    }
}

/// Создаёт API-слой (§5 `AGENTS.md`): мок или реальный клиент.
///
/// `NH_RS_MOCK_API=1` (или `true`) — `MockMangaApi` (разработка UI без
/// сети); иначе `NhentaiClient` (базовый URL настраивается через
/// `NH_RS_API_BASE_URL`, §2.1).
fn build_api() -> ApiHandle {
    let mock = std::env::var("NH_RS_MOCK_API")
        .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if mock {
        tracing::info!("NH_RS_MOCK_API — используется MockMangaApi");
        Arc::new(MockMangaApi::new())
    } else {
        Arc::new(NhentaiClient::new())
    }
}

/// Эффективный бэкенд хранения ключа.
///
/// Вне Linux `passphrase_file` недоступен (§6.2): если он вдруг попал в
/// настройки (битый файл), используем session-бэкенд — он всегда доступен.
fn effective_backend(backend: SecretBackend) -> SecretBackend {
    match backend {
        #[cfg(target_os = "linux")]
        SecretBackend::PassphraseFile => SecretBackend::PassphraseFile,
        #[cfg(not(target_os = "linux"))]
        SecretBackend::PassphraseFile => SecretBackend::Session,
        other => other,
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.screen {
            Screen::Onboarding => div().size_full().child(self.onboarding.clone()).child(
                // Отладочная кнопка: позволяет показать экран выбора
                // хранилища (§6.2) без реальной ошибки keyring.
                Button::new("app-open-storage")
                    .label("Выбрать хранилище")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.screen = Screen::StorageChoice;
                        cx.notify();
                    })),
            ),
            Screen::StorageChoice => div().size_full().child(self.storage_choice.clone()).child(
                Button::new("app-back-onboarding")
                    .label("Назад")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.screen = Screen::Onboarding;
                        cx.notify();
                    })),
            ),
            Screen::Library => {
                // ListState требует `&mut Window` — создаём лениво при первом показе.
                if self.library.is_none() {
                    let library = cx.new(|cx| LibraryView::new(window, cx, self.api.clone()));
                    // Открытие галереи (клик/Enter) → экран Details.
                    let list = library.read(cx).list().clone();
                    cx.subscribe(&list, Self::on_list_event).detach();
                    self.library = Some(library);
                }
                div()
                    .size_full()
                    .child(self.library.clone().expect("library set"))
            }
            Screen::Details => div()
                .size_full()
                .child(self.details.clone().expect("details set")),
            Screen::Reader => div()
                .size_full()
                .child(self.reader.clone().expect("reader set")),
        }
    }
}

impl AppView {
    /// Подписка на `ListEvent` из списка галерей: выбор → Details.
    ///
    /// `ix.row` — индекс видимой строки (поиск и пагинация меняют
    /// видимость), поэтому элемент берётся из делегата текущей страницы.
    fn on_list_event(
        this: &mut AppView,
        _list: Entity<gpui_component::list::ListState<crate::ui::library::GalleryDelegate>>,
        event: &gpui_component::list::ListEvent,
        cx: &mut Context<AppView>,
    ) {
        if let gpui_component::list::ListEvent::Confirm(ix) = event {
            let gallery = this.library.as_ref().and_then(|lib| {
                lib.read(cx)
                    .list()
                    .read(cx)
                    .delegate()
                    .gallery_at(ix.row)
                    .cloned()
            });
            if let Some(gallery) = gallery {
                this.open_gallery(gallery, cx);
            } else {
                tracing::warn!(row = ix.row, "строка списка не найдена в делегате");
            }
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();

    gpui_platform::application()
        .with_assets(gpui_kit_assets::Assets)
        .run(move |cx| {
            // Must run before any gpui-component feature is used.
            gpui_component::init(cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::centered(None, size(px(560.), px(640.)), cx)),
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(AppView::new);
                    // Components require their `Root` host as the window root view.
                    cx.new(|cx| Root::new(view, window, cx))
                },
            )
            .detach_and_log_err(cx);
        });
}
