//! nh-rs — desktop manga viewer for the nhentai API (Rust + GPUI).
//!
//! Этап 7a: теги и навигация (§3, §12 `AGENTS.md`). Экраны:
//! - Onboarding (§6/§6.2): ввод API-ключа, проверка `GET /user`,
//!   выбор хранилища при ошибке keyring, уведомления («ключ не принят
//!   сервисом», «вы вышли», смена ключа);
//! - Library: каталог (`GET /galleries`), поиск (`GET /search`) и режим
//!   «по тегу» (`GET /galleries/tagged`, этап 7a) через
//!   [`MangaApi`](crate::api::MangaApi) с серверной пагинацией; кнопки
//!   «Теги» и «Настройки»; пакетный экспорт страницы в CBZ (этап 9a);
//! - Tags (этап 7a): списки тегов `GET /tags/{type}` — теги, авторы,
//!   группы, паралели, персонажи, категории, языки; клик по тегу открывает
//!   галереи с тегом;
//! - Details: страница тайтла (`GET /galleries/{id}`), кликабельные теги,
//!   закладка («☆/★ В избранном»), «Продолжить со стр. N» (этап 8a), вход
//!   в ридер, экспорт галереи в CBZ (этап 9a, [`crate::export`]);
//! - Reader: чтение галереи — страницы грузятся [`ImageLoader`]
//!   (кэш память → диск → сеть, ротация зеркал i1–i4), виртуализированный
//!   список с плейсхолдерами нужной высоты и предзагрузкой (§8); открытие
//!   с заданной страницы и запись истории чтения при выходе (этап 8a);
//! - Saved (этап 8a): «Избранное» и «История» — локальное хранилище
//!   ([`crate::store`]: `data_dir/bookmarks.json`, `history.json`);
//! - Settings: тема оформления (§9), смена ключа, выход (§6).
//!
//! Жизненный цикл ключа (§6): при старте только keyring-бэкенд опрашивает
//! хранилище в `background_executor` (ключ найден → Library, записи нет →
//! Onboarding, хранилище недоступно → StorageChoice/«Повторить»). Дальше —
//! ленивая валидация: 401/403 с любого контент-экрана поднимает флаг,
//! AppView удаляет ключ и возвращает на Onboarding.
//!
//! Тема (§9): палитра в GPUI-глобали (модуль `ui::theme`), смена — запись в
//! `settings.toml` + [`gpui_component::Theme::change`] без пересоздания
//! экранов.
//!
//! [`MangaApi`](crate::api::MangaApi) — трейт (§5): UI зависит от трейта,
//! а не от reqwest.
//! Реализация выбирается при старте: `NH_RS_MOCK_API=1` → `MockMangaApi`,
//! иначе `NhentaiClient` (базовый URL можно переопределить через
//! `NH_RS_API_BASE_URL`). Зеркала изображений — `NH_RS_IMAGE_HOSTS`.
//!
//! Навигация: Onboarding → Library → Details → Reader → Details → Library;
//! Library → Settings. Состояние экранов — entities; переходы через
//! `cx.observe` + `entity.update` (раздел 7).
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::sync::Arc;

use crate::ui::shelf::Shelf;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::Button;

mod api;
mod desktop;
mod export;
mod images;
#[cfg(feature = "local-web")]
mod local_web;
mod network;
mod offline;
mod secrets;
mod settings;
mod store;
mod ui;
mod updates;

use crate::api::ApiHandle;
use crate::api::client::NhentaiClient;
use crate::api::mock::MockMangaApi;
use crate::api::models::{Gallery, Tag};
use crate::images::{DEFAULT_MEMORY_LIMIT_BYTES, ImageLoader, ImageLoaderHandle};
use crate::network::Network;
use crate::settings::{SecretBackend, Settings, ThemeSetting};
use crate::ui::details::DetailsView;
use crate::ui::followed::FollowedView;
use crate::ui::i18n;
use crate::ui::library::LibraryView;
use crate::ui::onboarding::{OnboardingOutcome, OnboardingView, StorageChoiceView};
use crate::ui::profile::ProfileView;
use crate::ui::reader::ReaderView;
use crate::ui::saved::{SavedMode, SavedView};
use crate::ui::settings::{SaveNotice, SettingsView};
use crate::ui::tags::TagsView;
use crate::ui::theme::{Palette, set_palette};

/// Корневой вид приложения: переключает экраны приложения.
struct AppView {
    /// API-слой (реальный клиент или мок — см. [`build_api`]).
    api: ApiHandle,
    account_key: Option<secrecy::SecretString>,
    /// Загрузчик изображений ридера: один на приложение (§8: кэш общий).
    loader: ImageLoaderHandle,
    /// Эффективный бэкенд хранения ключа (см. [`effective_backend`]).
    backend: SecretBackend,
    screen: Screen,
    shelf: Shelf,
    downloads: Entity<offline::Downloads>,
    connection: Entity<ui::connection::ConnectionView>,
    #[cfg(feature = "local-web")]
    local_access: Entity<ui::settings::LocalAccess>,
    details_origin: Screen,
    onboarding: Entity<OnboardingView>,
    storage_choice: Entity<StorageChoiceView>,
    /// Экран каталога (создаётся при первом показе, окно нужно полю поиска).
    library: Option<Entity<LibraryView>>,
    /// Тег для режима «по тегу» (этап 7a): при следующем показе Library
    /// создаётся через [`LibraryView::tagged`] и сбрасывается.
    pending_tag: Option<(Tag, Option<settings::Filters>)>,
    history: Vec<Previous>,
    forward: Vec<Previous>,
    /// Экран деталей (создаётся при открытии галереи).
    details: Option<Entity<DetailsView>>,
    /// Экран ридера (создаётся при открытии «Читать», этап 5).
    reader: Option<Entity<ReaderView>>,
    /// Экран настроек (создаётся по кнопке «Настройки», этап 6).
    settings: Option<Entity<SettingsView>>,
    profile: Option<Entity<ProfileView>>,
    /// Экран «Теги» (создаётся по кнопке «Теги», этап 7a).
    tags: Option<Entity<TagsView>>,
    /// Экран «Избранное / История» (создаётся по кнопкам Library, этап 8a).
    saved: Option<Entity<SavedView>>,
    /// Экран «Подписки» (создаётся по кнопке Library, этап 9b).
    followed: Option<Entity<FollowedView>>,
    /// Управляет плавным появлением контента при смене экранов.
    animations_enabled: bool,
}

/// Экраны приложения (этапы 2–7).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// Стартовое чтение ключа из keyring (§6 шаг 2).
    Boot,
    /// Ввод API-ключа.
    Onboarding,
    /// Выбор хранилища при ошибке keyring (§6.2).
    StorageChoice,
    /// Настройка подключения до входа.
    FirstConnection,
    /// Каталог галерей (этап 3); режим «по тегу» — этап 7a.
    Library,
    /// Подборка популярных галерей в порядке сервиса.
    Popular,
    /// Страница тайтла (этап 3).
    Details,
    /// Чтение галереи (этап 5).
    Reader,
    /// Настройки: тема, смена ключа, выход (этап 6).
    Settings,
    /// Профиль текущего аккаунта.
    Profile,
    /// Теги: авторы, группы, теги и т. п. (этап 7a).
    Tags,
    /// Избранное / история чтения (этап 8a, локальное хранилище).
    Saved,
    /// Подписки: отслеживаемые авторы и группы (этап 9b, локальное хранилище).
    Followed,
}

/// Сохраняем открытый экран вместе с полями ввода и позицией прокрутки.
enum Previous {
    Startup(Screen),
    Catalog(Entity<LibraryView>, Screen),
    Details(Entity<DetailsView>, Screen),
    Reader(Entity<ReaderView>, Entity<DetailsView>, Screen),
    Saved(Entity<SavedView>),
    Tags(Entity<TagsView>),
    Settings(Entity<SettingsView>),
    Profile(Entity<ProfileView>),
    Followed,
}

impl AppView {
    fn current_previous(&self) -> Option<Previous> {
        match self.screen {
            Screen::Boot | Screen::Onboarding | Screen::StorageChoice | Screen::FirstConnection => {
                Some(Previous::Startup(self.screen))
            }
            Screen::Library | Screen::Popular => self
                .library
                .clone()
                .map(|view| Previous::Catalog(view, self.screen)),
            Screen::Details => self
                .details
                .clone()
                .map(|d| Previous::Details(d, self.details_origin)),
            Screen::Reader => {
                let reader = self.reader.clone()?;
                let details = self.details.clone()?;
                Some(Previous::Reader(reader, details, self.details_origin))
            }
            Screen::Saved => self.saved.clone().map(Previous::Saved),
            Screen::Tags => self.tags.clone().map(Previous::Tags),
            Screen::Settings => self.settings.clone().map(Previous::Settings),
            Screen::Profile => self.profile.clone().map(Previous::Profile),
            Screen::Followed => Some(Previous::Followed),
        }
    }
    fn remember(&mut self) {
        let previous = self.current_previous();
        if let Some(previous) = previous {
            if self.history.len() >= 16 {
                self.history.remove(0);
            }
            self.history.push(previous);
        }
        self.forward.clear();
    }
    fn back(&mut self, cx: &mut Context<Self>) {
        if self.screen == Screen::Reader {
            self.close_reader(cx);
            self.screen = Screen::Details;
            cx.notify();
            return;
        }
        if matches!(
            self.screen,
            Screen::Boot | Screen::Onboarding | Screen::StorageChoice | Screen::FirstConnection
        ) {
            return;
        }
        if let Some(current) = self.current_previous() {
            self.forward.push(current);
        }
        self.details = None;
        match self.history.pop() {
            None => {
                self.go_home(cx);
                return;
            }
            Some(Previous::Startup(screen)) => self.screen = screen,
            Some(Previous::Catalog(library, screen)) => {
                self.library = Some(library.clone());
                self.screen = screen;
                library.update(cx, |view, cx| {
                    view.set_back_enabled(!self.history.is_empty());
                    view.sync_bookmarks(cx);
                    view.restore_filters(cx);
                });
            }
            Some(Previous::Details(details, origin)) => {
                details.update(cx, |view, cx| view.refresh_account(cx));
                self.details = Some(details);
                self.details_origin = origin;
                self.screen = Screen::Details;
            }
            Some(Previous::Reader(reader, details, origin)) => {
                self.reader = Some(reader);
                self.details = Some(details);
                self.details_origin = origin;
                self.screen = Screen::Reader;
            }
            Some(Previous::Saved(saved)) => {
                saved.update(cx, |v, cx| v.refresh(cx));
                self.saved = Some(saved);
                self.screen = Screen::Saved;
            }
            Some(Previous::Tags(tags)) => {
                self.tags = Some(tags);
                self.screen = Screen::Tags;
            }
            Some(Previous::Settings(settings)) => {
                self.settings = Some(settings);
                self.screen = Screen::Settings;
            }
            Some(Previous::Profile(profile)) => {
                self.profile = Some(profile);
                self.screen = Screen::Profile;
            }
            Some(Previous::Followed) => self.screen = Screen::Followed,
        }
        self.sync_followed(cx);
        cx.notify();
    }

    fn go_forward(&mut self, cx: &mut Context<Self>) {
        let Some(next) = self.forward.pop() else {
            return;
        };
        if let Some(current) = self.current_previous() {
            self.history.push(current);
        }
        if self.screen == Screen::Reader {
            self.reader = None;
        }
        self.details = None;
        match next {
            Previous::Startup(screen) => self.screen = screen,
            Previous::Catalog(library, screen) => {
                self.library = Some(library.clone());
                self.screen = screen;
                library.update(cx, |view, cx| {
                    view.set_back_enabled(true);
                    view.sync_bookmarks(cx);
                    view.restore_filters(cx);
                });
            }
            Previous::Details(details, origin) => {
                details.update(cx, |view, cx| view.refresh_account(cx));
                self.details = Some(details);
                self.details_origin = origin;
                self.screen = Screen::Details;
            }
            Previous::Reader(reader, details, origin) => {
                self.reader = Some(reader);
                self.details = Some(details);
                self.details_origin = origin;
                self.screen = Screen::Reader;
            }
            Previous::Saved(saved) => {
                saved.update(cx, |v, cx| v.refresh(cx));
                self.saved = Some(saved);
                self.screen = Screen::Saved;
            }
            Previous::Tags(tags) => {
                self.tags = Some(tags);
                self.screen = Screen::Tags;
            }
            Previous::Settings(settings) => {
                self.settings = Some(settings);
                self.screen = Screen::Settings;
            }
            Previous::Profile(profile) => {
                self.profile = Some(profile);
                self.screen = Screen::Profile;
            }
            Previous::Followed => self.screen = Screen::Followed,
        }
        self.sync_followed(cx);
        cx.notify();
    }

    fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let network = Network::new(settings.proxy.clone());
        let api = build_api(network.clone());
        let loader = Arc::new(ImageLoader::new(DEFAULT_MEMORY_LIMIT_BYTES, network));
        let recent = store::load_history().into_iter().next();
        Self::with_resources(settings, api, loader, recent, offline::library_root(), cx)
    }

    fn with_resources(
        settings: Settings,
        api: ApiHandle,
        loader: ImageLoaderHandle,
        recent: Option<store::HistoryEntry>,
        offline_root: Option<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        i18n::set_language(settings.language);
        let network = loader.network().clone();
        let connection = cx.new(|_| ui::connection::ConnectionView::new(network.clone()));
        let backend = effective_backend(settings.secret_backend);
        let onboarding = cx.new(|cx| OnboardingView::new(cx, api.clone(), backend, None));
        let storage_choice = cx.new(|_cx| StorageChoiceView::new());

        // Onboarding сообщил «хранилище недоступно» → экран выбора (§6.2).
        cx.observe(&onboarding, Self::on_onboarding_notify).detach();
        // Выбор хранилища зафиксирован → применить (§6.2: settings.toml + бэкенд).
        cx.observe(&storage_choice, Self::on_storage_choice_notify)
            .detach();

        #[cfg(feature = "local-web")]
        let local_access = {
            let (tx, mut rx) = tokio::sync::mpsc::channel(32);
            cx.spawn(async move |this, cx| {
                while let Some(event) = rx.recv().await {
                    if this
                        .update(cx, |app, cx| app.on_local_web(event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            cx.new(|_| {
                ui::settings::LocalAccess::new(
                    api.clone(),
                    loader.clone(),
                    tx,
                    settings.local_web_default_address,
                )
            })
        };
        let mut this = Self {
            api,
            account_key: None,
            shelf: Shelf::new(loader.clone(), recent, cx),
            downloads: cx.new(|cx| offline::Downloads::new(loader.clone(), offline_root, cx)),
            connection,
            #[cfg(feature = "local-web")]
            local_access,
            details_origin: Screen::Library,
            loader,
            backend,
            screen: Screen::Onboarding,
            onboarding,
            storage_choice,
            library: None,
            pending_tag: None,
            history: Vec::new(),
            forward: Vec::new(),
            details: None,
            reader: None,
            settings: None,
            profile: None,
            tags: None,
            saved: None,
            followed: None,
            animations_enabled: settings.animations_enabled,
        };
        cx.observe(&this.downloads, |_, _, cx| cx.notify()).detach();
        // Стартовая проверка (§6 шаг 2): только keyring-бэкенд опрашивает
        // хранилище (блокирующий D-Bus / Credential Manager / Keychain →
        // `background_executor`). Session и PassphraseFile — сразу
        // Onboarding (фразу пользователь вводит сам).
        if let Some(id) = settings
            .proxy
            .credential
            .filter(|_| settings.proxy.mode.manual())
        {
            this.screen = Screen::Boot;
            let lookup = cx
                .background_executor()
                .spawn(async move { Network::restore(settings.proxy, id) });
            cx.spawn(async move |this, cx| {
                let connection = lookup.await;
                let _ = this.update(cx, |app, cx| {
                    network.replace(connection);
                    if app.backend == SecretBackend::Keyring {
                        app.boot_keyring(cx);
                    } else {
                        app.finish_boot(Screen::Onboarding, cx);
                    }
                });
            })
            .detach();
        } else if backend == SecretBackend::Keyring {
            this.boot_keyring(cx);
        }
        this
    }

    /// Стартовое чтение ключа из keyring (§6 шаг 2): ключ найден → Library,
    /// записи нет → Onboarding, хранилище недоступно → StorageChoice
    /// (§6.2, на Windows тот же экран с кнопкой «Повторить»).
    fn boot_keyring(&mut self, cx: &mut Context<Self>) {
        self.screen = Screen::Boot;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { secrets::read_keyring_key() });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let result = task.await;
            this.update(cx, |this, cx| {
                let screen = match result {
                    Ok(Some(key)) => {
                        this.account_key = Some(key);
                        // Ключ есть — сразу каталог; валидация ленивая (§6):
                        // 401/403 с контент-экрана вернёт на Onboarding.
                        Screen::Library
                    }
                    Ok(None) => Screen::Onboarding,
                    Err(err) => {
                        tracing::warn!(%err, "хранилище недоступно при старте");
                        Screen::StorageChoice
                    }
                };
                this.finish_boot(screen, cx);
            })
            .ok();
        })
        .detach();
    }

    fn finish_boot(&mut self, screen: Screen, cx: &mut Context<Self>) {
        if let Some(Previous::Startup(previous @ Screen::Boot)) = self.history.last_mut() {
            *previous = screen;
        } else {
            self.screen = screen;
        }
        cx.notify();
    }

    fn on_onboarding_notify(
        this: &mut AppView,
        entity: Entity<OnboardingView>,
        cx: &mut Context<AppView>,
    ) {
        if this.onboarding != entity {
            return;
        }
        if let Some(language) = entity.update(cx, |view, _| view.take_language_pick()) {
            let mut settings = Settings::load();
            settings.language = language;
            let saved = match settings.save() {
                Ok(()) => true,
                Err(err) => {
                    tracing::warn!(%err, "не удалось сохранить язык onboarding");
                    false
                }
            };
            i18n::set_language(language);
            entity.update(cx, |view, cx| view.show_language_save_result(saved, cx));
            cx.refresh_windows();
            cx.notify();
            return;
        }
        let in_settings = this.screen == Screen::Settings
            && matches!(
                this.history.last(),
                Some(Previous::Startup(Screen::Onboarding))
            );
        if !in_settings && this.screen != Screen::Onboarding {
            return;
        }
        let next = match entity.read(cx).outcome() {
            Some(OnboardingOutcome::StorageUnavailable) => Screen::StorageChoice,
            Some(OnboardingOutcome::KeySaved) => {
                this.account_key = entity.update(cx, |view, _| view.take_saved_key());
                Screen::Library
            }
            _ => return,
        };
        if in_settings {
            *this.history.last_mut().unwrap() = Previous::Startup(next);
        } else {
            this.screen = next;
        }
        cx.notify();
    }

    fn on_storage_choice_notify(
        this: &mut AppView,
        _entity: Entity<StorageChoiceView>,
        cx: &mut Context<AppView>,
    ) {
        if let Some(backend) = this.storage_choice.update(cx, |view, _| view.choice.take()) {
            if backend == SecretBackend::Keyring {
                // «Повторить» (§6.2): записать настройку и заново опросить
                // хранилище — ключ мог появиться после запуска gnome-keyring.
                this.save_backend(backend);
                this.boot_keyring(cx);
            } else {
                this.apply_backend(backend, cx);
            }
        }
    }

    /// Записывает выбор хранилища в `settings.toml` и обновляет эффективный
    /// бэкенд (§6.2).
    fn save_backend(&mut self, backend: SecretBackend) {
        let mut settings = Settings::load();
        settings.secret_backend = backend;
        if let Err(err) = settings.save() {
            tracing::warn!(%err, "не удалось записать settings.toml — выбор не переживёт перезапуск");
        }
        self.backend = effective_backend(backend);
    }

    /// Применяет выбор хранилища: пишет `secret_backend` в `settings.toml`
    /// и пересоздаёт Onboarding с новым бэкендом (§6.2). API не меняется —
    /// бэкенд влияет только на хранение ключа.
    fn apply_backend(&mut self, backend: SecretBackend, cx: &mut Context<Self>) {
        self.save_backend(backend);
        self.reset_to_onboarding(None, cx);
    }

    /// Пересоздаёт Onboarding с уведомлением и показывает его (§6: ленивая
    /// валидация, «Выйти», смена ключа). Наблюдатель старого экрана отвязался
    /// вместе с сущностью; подписываемся на новый.
    fn reset_to_onboarding(&mut self, notice: Option<&'static str>, cx: &mut Context<Self>) {
        #[cfg(feature = "local-web")]
        self.local_access.update(cx, |view, cx| view.stop(cx));
        self.account_key = None;
        self.close_reader(cx);
        self.saved = None;
        self.settings = None;
        self.profile = None;
        self.details = None;
        self.library = None;
        self.tags = None;
        self.history.clear();
        self.forward.clear();
        self.followed = None;
        self.pending_tag = None;
        self.onboarding =
            cx.new(|cx| OnboardingView::new(cx, self.api.clone(), self.backend, notice));
        cx.observe(&self.onboarding, Self::on_onboarding_notify)
            .detach();
        self.screen = Screen::Onboarding;
        cx.notify();
    }

    /// Открывает галерею (экран Details, этап 4: детали грузятся самим
    /// экраном через `GET /galleries/{id}`).
    fn open_gallery(&mut self, id: u64, cx: &mut Context<Self>) {
        self.remember();
        if self.screen != Screen::Details {
            self.details_origin = self.screen;
        }
        let details = cx.new(|cx| {
            let mut details = DetailsView::new(
                self.api.clone(),
                self.loader.clone(),
                self.downloads.clone(),
                id,
                cx,
            );
            if let Some(key) = &self.account_key {
                details.connect_account(key.clone(), cx);
            }
            details
        });
        // «Назад» на экране деталей → notify → возвращаемся в Library.
        cx.observe(&details, Self::on_details_notify).detach();
        self.details = Some(details);
        self.screen = Screen::Details;
        cx.notify();
    }

    fn resume_gallery(&mut self, id: u64, page: usize, cx: &mut Context<Self>) {
        self.open_gallery(id, cx);
        if let Some(details) = &self.details {
            details.update(cx, |view, _| view.resume_after_load(page));
        }
    }

    fn return_to_library(&mut self, cx: &mut Context<Self>) {
        if self.screen == Screen::Library {
            return;
        }
        self.remember();
        self.details = None;
        if self
            .library
            .as_ref()
            .is_some_and(|view| view.read(cx).is_popular(cx))
        {
            self.library = None;
        }
        if let Some(library) = &self.library {
            library.update(cx, |view, cx| {
                view.set_back_enabled(true);
                view.restore_filters(cx);
                view.sync_bookmarks(cx);
            });
        }
        self.screen = Screen::Library;
        self.sync_followed(cx);
        cx.notify();
    }

    fn open_popular(&mut self, cx: &mut Context<Self>) {
        if self.screen == Screen::Popular {
            return;
        }
        self.remember();
        self.details = None;
        self.library = None;
        self.pending_tag = None;
        self.screen = Screen::Popular;
        cx.notify();
    }

    /// Details сообщил «Назад» → исходный раздел; «Читать» → экран Reader
    /// (этап 5). Сущность Details сохраняется: возврат из ридера — обратно
    /// на неё (состояние галереи не сбрасывается). 401/403 → ленивая
    /// валидация ключа (§6, этап 6).
    fn on_details_notify(
        this: &mut AppView,
        entity: Entity<DetailsView>,
        cx: &mut Context<AppView>,
    ) {
        if entity.update(cx, |view, _| view.take_key_rejected()) {
            this.on_key_rejected(cx);
            return;
        }
        if this.screen != Screen::Details || this.details.as_ref() != Some(&entity) {
            return;
        }
        if let Some(gallery) = entity.read(cx).loaded_gallery() {
            let id = gallery.id;
            let tags = gallery.tags.clone();
            let artists = gallery.artists();
            if let Some(library) = &this.library {
                library.update(cx, |view, cx| view.remember_details_tags(id, tags, cx));
            }
            if let Some(saved) = &this.saved {
                saved.update(cx, |view, cx| view.remember_artists(id, artists, cx));
            }
        }
        if entity.read(cx).back_requested() {
            entity.update(cx, |view, _| {
                view.take_back();
            });
            this.back(cx);
            return;
        }
        // Клик по тегу (этап 7a): открыть галереи с этим тегом.
        if let Some(tag) = entity.update(cx, |view, _| view.take_tag_clicked()) {
            this.open_tagged_library(tag, cx);
            return;
        }
        if entity.read(cx).read_requested() {
            entity.update(cx, |view, _| {
                view.take_read();
            });
            // «Продолжить со стр. N» (этап 8a): ридер открывается с этой
            // страницы; «Читать» оставляет `None` → первая страница.
            let start_page = entity.update(cx, |view, _| view.take_read_from());
            if let Some(gallery) = entity.read(cx).loaded_gallery().cloned() {
                this.open_reader(gallery, start_page, cx);
            } else {
                tracing::warn!("«Читать» без загруженной галереи — пропущено");
            }
        }
        // Details owns the CBZ progress indicator; propagate updates to the
        // root so navigation and shared observers stay in sync.
        cx.notify();
    }

    /// Сервер отклонил ключ (401/403, ленивая валидация §6): удалить ключ
    /// согласно бэкенду (в фоне, §7) и вернуть пользователя на Onboarding
    /// с уведомлением.
    fn on_key_rejected(&mut self, cx: &mut Context<Self>) {
        tracing::warn!("сервер отклонил ключ (401/403) — удаление и возврат на Onboarding");
        let backend = self.backend;
        cx.background_executor()
            .spawn(async move {
                secrets::delete_stored_key(backend);
            })
            .detach();
        self.reset_to_onboarding(
            Some("Ключ не принят сервисом. Введите API-ключ заново."),
            cx,
        );
    }

    /// Каталог запрашивает переход в детали.
    fn on_library_notify(
        this: &mut AppView,
        entity: Entity<LibraryView>,
        cx: &mut Context<AppView>,
    ) {
        if entity.update(cx, |view, cx| view.take_key_rejected(cx)) {
            this.on_key_rejected(cx);
            return;
        }
        if !matches!(this.screen, Screen::Library | Screen::Popular)
            || this.library.as_ref() != Some(&entity)
        {
            return;
        }
        if entity.update(cx, |v, _| v.take_back()) {
            this.back(cx);
            return;
        }
        if let Some(id) = entity.update(cx, |view, cx| view.take_loaded_subscription(cx))
            && let Some(followed) = &this.followed
        {
            followed.update(cx, |view, cx| view.acknowledge(id, cx));
        }
        if let Some(tag) = entity.update(cx, |view, _| view.take_follow_request()) {
            let followed = this.ensure_followed(cx);
            followed.update(cx, |view, cx| view.toggle(tag, this.api.clone(), cx));
            return;
        }
        if let Some(tag) = entity.update(cx, |view, _| view.take_tag_clicked()) {
            this.open_tagged_library(tag, cx);
            return;
        }
        if let Some(id) = entity.update(cx, |view, _| view.take_open_gallery()) {
            this.open_gallery(id, cx);
        }
    }

    /// Открывает экран настроек (этапы 6–7b): тема, фильтры, смена ключа, выход.
    fn open_settings(&mut self, cx: &mut Context<Self>) {
        if self.screen == Screen::Settings || self.onboarding.read(cx).logout_pending() {
            return;
        }
        self.remember();
        self.close_reader(cx);
        self.details = None;
        let theme = Settings::load().theme;
        let view = cx.new(|cx| {
            SettingsView::new(
                self.api.clone(),
                theme,
                self.backend,
                self.downloads.clone(),
                self.connection.clone(),
                self.loader.network().clone(),
                cx,
            )
        });
        #[cfg(feature = "local-web")]
        view.update(cx, |view, _| {
            view.attach_local_access(self.local_access.clone())
        });
        cx.observe(&view, Self::on_settings_notify).detach();
        self.settings = Some(view);
        self.screen = Screen::Settings;
        cx.notify();
    }

    fn open_profile(&mut self, cx: &mut Context<Self>) {
        if self.screen == Screen::Profile {
            return;
        }
        let Some(key) = self.account_key.clone() else {
            return;
        };
        self.remember();
        self.details = None;
        self.profile =
            Some(cx.new(|cx| {
                ProfileView::own(self.api.clone(), key, self.loader.network().clone(), cx)
            }));
        self.screen = Screen::Profile;
        cx.notify();
    }

    /// Открывает экран «Теги» (этап 7a): авторы, группы, теги и т. п.
    fn open_tags(&mut self, cx: &mut Context<Self>) {
        if self.screen == Screen::Tags {
            return;
        }
        self.remember();
        self.details = None;
        let tags = cx.new(|cx| TagsView::new(self.api.clone(), cx));
        cx.observe(&tags, Self::on_tags_notify).detach();
        self.tags = Some(tags);
        self.sync_followed(cx);
        self.screen = Screen::Tags;
        cx.notify();
    }

    /// Открывает экран «Избранное / История» (этап 8a): данные — локальное
    /// хранилище ([`crate::store`]), экран читает его при создании.
    fn open_saved(&mut self, mode: SavedMode, cx: &mut Context<Self>) {
        if self.screen == Screen::Saved
            && self
                .saved
                .as_ref()
                .is_some_and(|v| v.read(cx).mode() == mode)
        {
            return;
        }
        self.remember();
        self.details = None;
        let saved = cx.new(|cx| {
            let mut view = SavedView::new(
                mode,
                self.api.clone(),
                self.loader.clone(),
                self.downloads.clone(),
                cx,
            );
            if mode == SavedMode::Favorites
                && let Some(key) = &self.account_key
            {
                view.connect_account(key.clone(), cx);
            }
            view
        });
        cx.observe(&saved, Self::on_saved_notify).detach();
        self.saved = Some(saved);
        self.screen = Screen::Saved;
        cx.notify();
    }

    /// Открывает экран «Подписки» (этап 9b): отслеживаемые авторы и группы —
    /// локальное хранилище ([`crate::store`]), экран читает его при создании.
    fn ensure_followed(&mut self, cx: &mut Context<Self>) -> Entity<FollowedView> {
        self.followed
            .get_or_insert_with(|| {
                let followed =
                    cx.new(|_| FollowedView::new(self.api.clone(), self.account_key.clone()));
                cx.observe(&followed, Self::on_followed_notify).detach();
                followed
            })
            .clone()
    }
    fn sync_followed(&self, cx: &mut Context<Self>) {
        let (busy, status) = self
            .followed
            .as_ref()
            .map(|view| view.read(cx).state())
            .unwrap_or_default();
        if let Some(tags) = &self.tags {
            tags.update(cx, |v, cx| v.sync_followed(busy, status.clone(), cx));
        }
        if let Some(library) = &self.library {
            library.update(cx, |v, cx| v.sync_followed(busy, status, cx));
        }
    }
    fn open_followed(&mut self, cx: &mut Context<Self>) {
        if self.screen == Screen::Followed {
            return;
        }
        self.remember();
        self.details = None;
        self.ensure_followed(cx);
        self.screen = Screen::Followed;
        cx.notify();
    }

    /// Подписки сообщил действие: выбор тега / возврат.
    fn on_followed_notify(
        this: &mut AppView,
        entity: Entity<FollowedView>,
        cx: &mut Context<AppView>,
    ) {
        if entity.update(cx, |v, _| v.take_key_rejected()) {
            this.on_key_rejected(cx);
            return;
        }
        this.sync_followed(cx);
        if let Some(tag) = entity.update(cx, |v, _| v.take_tag_selected()) {
            let filters = entity.read(cx).filters(tag.id);
            this.open_tagged_library(tag, cx);
            if let Some((_, preset)) = &mut this.pending_tag {
                *preset = Some(filters);
            }
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.back(cx);
        }
    }

    /// Saved сообщил действие: выбор галереи / возврат.
    fn on_saved_notify(this: &mut AppView, entity: Entity<SavedView>, cx: &mut Context<AppView>) {
        if let Some(tag) = entity.update(cx, |view, _| view.take_tag_clicked()) {
            this.open_tagged_library(tag, cx);
            return;
        }
        if let Some(id) = entity.update(cx, |view, _| view.take_open()) {
            this.open_gallery(id, cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.back(cx);
        }
    }

    /// «Теги» сообщил действие: выбор тега / возврат / отклонённый ключ.
    fn on_tags_notify(this: &mut AppView, entity: Entity<TagsView>, cx: &mut Context<AppView>) {
        if entity.update(cx, |view, _| view.take_key_rejected()) {
            this.on_key_rejected(cx);
            return;
        }
        if let Some(tag) = entity.update(cx, |v, _| v.take_follow_request()) {
            let followed = this.ensure_followed(cx);
            followed.update(cx, |view, cx| view.toggle(tag, this.api.clone(), cx));
            return;
        }
        // Клик по тегу → галереи с тегом (этап 7a).
        if let Some(tag) = entity.update(cx, |view, _| view.take_tag_selected()) {
            this.open_tagged_library(tag, cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.back(cx);
        }
    }

    /// Открывает Library в режиме «по тегу» (этап 7a): галереи с тегом
    /// (`GET /galleries/tagged`). Текущий экран каталога сбрасывается —
    /// «Назад» из деталей вернётся к списку по тегу.
    fn open_tagged_library(&mut self, tag: Tag, cx: &mut Context<Self>) {
        self.remember();
        self.details = None;
        self.pending_tag = Some((tag, None));
        self.library = None;
        self.screen = Screen::Library;
        cx.notify();
    }

    /// Settings сообщил действие: выбор темы / сохранение фильтров /
    /// смена ключа / выход / назад.
    fn on_settings_notify(
        this: &mut AppView,
        entity: Entity<SettingsView>,
        cx: &mut Context<AppView>,
    ) {
        if let Some(pick) = entity.update(cx, |view, _| view.take_theme_pick()) {
            let notice = this.apply_theme(pick, cx);
            entity.update(cx, |view, cx| view.show_theme_save_result(notice, cx));
            return;
        }
        if let Some(language) = entity.update(cx, |view, _| view.take_language_pick()) {
            let mut settings = Settings::load();
            settings.language = language;
            let notice = SaveNotice::from_result(settings.save());
            i18n::set_language(language);
            entity.update(cx, |view, cx| view.show_language_save_result(notice, cx));
            cx.refresh_windows();
            cx.notify();
            return;
        }
        // Фильтры сохранены (этап 7b): перечитать пресет из settings.toml
        // и обновить каталог (если он открыт).
        if entity.update(cx, |view, _| view.take_filters_saved()) {
            let filters = Settings::load().filters;
            if let Some(library) = &this.library {
                library.update(cx, |view, cx| view.refresh_filters(filters, cx));
            }
            cx.notify();
            return;
        }
        if let Some(enabled) = entity.update(cx, |view, _| view.take_animations_changed()) {
            this.animations_enabled = enabled;
            cx.set_reduce_motion(!enabled);
            cx.notify();
            return;
        }
        if this.onboarding.read(cx).logout_pending()
            || desktop::Desktop::get(cx).is_some_and(|desktop| desktop.read(cx).signing_out())
        {
            return;
        }
        if entity.update(cx, |view, _| view.take_change_key()) {
            // Смена ключа (§6): повтор Onboarding; сохранение перезапишет
            // запись в хранилище.
            this.reset_to_onboarding(Some("Введите новый API-ключ."), cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_logout()) {
            this.logout(cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.back(cx);
        }
    }

    /// Revoke access immediately. The new onboarding view owns deletion and retry.
    fn logout(&mut self, cx: &mut Context<Self>) {
        self.reset_to_onboarding(None, cx);
        self.onboarding.update(cx, |view, cx| {
            view.remove_key(secrets::try_delete_stored_key, cx)
        });
    }

    fn removing_key(&self, cx: &App) -> bool {
        self.onboarding.read(cx).removing_key()
    }

    /// Применяет тему (§9, этап 6): палитра в глобаль + виджеты
    /// gpui-component + запись в `settings.toml`. Экраны не пересоздаются:
    /// палитра читается из глобали в `render`, [`gpui_component::Theme::change`]
    /// перерисовывает все окна.
    fn apply_theme(&mut self, setting: ThemeSetting, cx: &mut Context<Self>) -> SaveNotice {
        let mut settings = Settings::load();
        settings.theme = setting;
        let notice = SaveNotice::from_result(settings.save());
        Self::render_theme(setting, cx);
        notice
    }

    fn render_theme(setting: ThemeSetting, cx: &mut Context<Self>) {
        gpui_component::Theme::change(theme_mode(setting), None, cx);
        set_palette(Palette::selected(setting), cx);
        ui::scale::refresh_theme(cx);
        cx.notify();
    }

    #[cfg(feature = "local-web")]
    fn on_local_web(&mut self, event: local_web::UiEvent, cx: &mut Context<Self>) {
        use local_web::UiEvent;
        match event {
            UiEvent::Bookmarks => {
                if let Some(library) = &self.library {
                    library.update(cx, |view, cx| view.sync_bookmarks(cx));
                }
                if let Some(details) = &self.details {
                    details.update(cx, |view, cx| view.sync_web_bookmark(cx));
                }
                if let Some(saved) = &self.saved
                    && saved.read(cx).mode() == SavedMode::Bookmarks
                {
                    saved.update(cx, |view, cx| view.refresh(cx));
                }
            }
            UiEvent::History(entry) => {
                if let Some(details) = &self.details {
                    details.update(cx, |view, cx| view.sync_web_progress(&entry, cx));
                }
                if let Some(saved) = &self.saved
                    && saved.read(cx).mode() == SavedMode::History
                {
                    saved.update(cx, |view, cx| view.refresh(cx));
                }
                self.shelf.update_recent(entry, cx);
                cx.notify();
            }
            UiEvent::Appearance(write) => {
                write.apply(|change| {
                    let mut settings = Settings::load();
                    if let Some(theme) = change.theme {
                        settings.theme = theme;
                    }
                    if let Some(language) = change.language {
                        settings.language = language;
                    }
                    settings.save().map_err(std::io::Error::other)?;
                    if change.theme.is_some() {
                        Self::render_theme(settings.theme, cx);
                    }
                    if change.language.is_some() {
                        i18n::set_language(settings.language);
                        cx.refresh_windows();
                    }
                    if let Some(view) = &self.settings {
                        view.update(cx, |view, cx| view.sync_appearance(&settings, cx));
                    }
                    Ok(())
                });
            }
            UiEvent::Comments(request) => {
                let api = self.api.clone();
                let key = self.account_key.clone();
                cx.spawn(async move |_, _| request.run(api, key).await)
                    .detach();
            }
            UiEvent::Favorite(request) => {
                let api = self.api.clone();
                let key = self.account_key.clone();
                cx.spawn(async move |this, cx| {
                    if let Some(id) = request.run(api, key).await {
                        let _ = this.update(cx, |app, cx| {
                            if let Some(details) = &app.details {
                                details.update(cx, |view, cx| view.sync_web_favorite(id, cx));
                            }
                            if let Some(saved) = &app.saved
                                && saved.read(cx).mode() == SavedMode::Favorites
                            {
                                saved.update(cx, |view, cx| view.refresh(cx));
                            }
                        });
                    }
                })
                .detach();
            }
        }
    }

    /// Открывает ридер (экран Reader, этап 5): страницы загруженной
    /// галереи. [`ImageLoaderHandle`] общий — кэш страниц переживает
    /// переходы между галереями. `start_page` — страница (1-based), с
    /// которой открывается ридер («Продолжить со стр. N», этап 8a); `None` —
    /// первая страница.
    fn open_reader(&mut self, gallery: Gallery, start_page: Option<usize>, cx: &mut Context<Self>) {
        let loader = self.loader.clone();
        let start = start_page.unwrap_or(1);
        // Настройки чтения (этап 8b): режим и RTL переживают перезапуск.
        let settings = Settings::load();
        let reader = cx.new(|cx| ReaderView::new(gallery, loader, start, &settings, cx));
        // Номер текущей страницы входит в системный заголовок окна.
        cx.observe(&reader, |this, reader, cx| {
            if this.screen == Screen::Reader
                && this.reader.as_ref() == Some(&reader)
                && reader.read(cx).finished
            {
                this.back(cx);
            } else {
                cx.notify();
            }
        })
        .detach();
        self.reader = Some(reader);
        self.screen = Screen::Reader;
        cx.notify();
    }

    fn close_reader(&mut self, cx: &mut Context<Self>) {
        if let Some(reader) = self.reader.take() {
            let entry = reader.read(cx).history_entry();
            let last_page = entry.last_page;
            self.shelf.update_recent(entry.clone(), cx);
            if let Some(details) = &self.details {
                details.update(cx, |view, _| view.set_last_page(last_page));
            }
            cx.background_executor()
                .spawn(async move {
                    if let Err(err) = store::record_reading(entry) {
                        tracing::warn!(%err, "не удалось записать историю чтения");
                    }
                })
                .detach();
        }
    }

    fn go_home(&mut self, cx: &mut Context<Self>) {
        self.close_reader(cx);
        self.history.clear();
        self.forward.clear();
        self.pending_tag = None;
        self.library = None;
        self.details = None;
        self.settings = None;
        self.profile = None;
        self.tags = None;
        self.saved = None;
        self.screen = Screen::Library;
        cx.notify();
    }
}

/// Создаёт API-слой (§5 `AGENTS.md`): мок или реальный клиент.
///
/// `NH_RS_MOCK_API=1` (или `true`) — `MockMangaApi` (разработка UI без
/// сети); иначе `NhentaiClient` (базовый URL настраивается через
/// `NH_RS_API_BASE_URL`, §2.1).
fn build_api(network: Network) -> ApiHandle {
    let mock = std::env::var("NH_RS_MOCK_API")
        .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if mock {
        tracing::info!("NH_RS_MOCK_API — используется MockMangaApi");
        Arc::new(MockMangaApi::new())
    } else {
        Arc::new(NhentaiClient::with_network(network))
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

/// Тема §9 → [`gpui_component::ThemeMode`] (виджеты gpui-component).
fn theme_mode(setting: ThemeSetting) -> gpui_component::ThemeMode {
    match setting {
        ThemeSetting::Dark => gpui_component::ThemeMode::Dark,
        ThemeSetting::Sepia | ThemeSetting::Sakura | ThemeSetting::Light => {
            gpui_component::ThemeMode::Light
        }
        ThemeSetting::Amoled | ThemeSetting::Midnight | ThemeSetting::Matcha => {
            gpui_component::ThemeMode::Dark
        }
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let home_enabled = !matches!(
            self.screen,
            Screen::Boot | Screen::Onboarding | Screen::StorageChoice | Screen::FirstConnection
        );
        let content = match self.screen {
            Screen::Boot => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .child(i18n::tr("Проверка сохранённого ключа…")),
                ),
            Screen::Onboarding if self.onboarding.read(cx).logout_pending() => {
                div().size_full().child(self.onboarding.clone())
            }
            Screen::Onboarding => div()
                .size_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("app-onboarding-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(self.onboarding.clone()),
                )
                .child(
                    // Отладочная кнопка: позволяет показать экран выбора
                    // хранилища (§6.2) без реальной ошибки keyring.
                    gpui_component::h_flex()
                        .gap_2()
                        .p_2()
                        .flex_wrap()
                        .child(
                            Button::new("app-open-storage")
                                .label(i18n::tr_static("Выбрать хранилище"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.screen = Screen::StorageChoice;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("app-open-connection")
                                .label(i18n::tr("Подключение"))
                                .disabled(self.onboarding.read(cx).busy())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.screen = Screen::FirstConnection;
                                    cx.notify();
                                })),
                        ),
                ),
            Screen::FirstConnection => gpui_component::v_flex()
                .size_full()
                .child(
                    ui::components::screen_header()
                        .child(ui::components::back_button("connection-back").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.screen = Screen::Onboarding;
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(i18n::tr("Подключение")),
                        ),
                )
                .child(
                    div()
                        .id("first-connection-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p_4()
                        .child(self.connection.clone()),
                ),
            Screen::StorageChoice => div()
                .size_full()
                .flex()
                .flex_col()
                .child(ui::components::screen_header().child(
                    ui::components::back_button("app-back-onboarding").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.screen = Screen::Onboarding;
                            cx.notify();
                        },
                    )),
                ))
                .child(
                    div()
                        .id("app-storage-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(self.storage_choice.clone()),
                ),
            Screen::Library | Screen::Popular => {
                // Поле поиска требует `&mut Window` — создаём лениво при первом показе.
                if self.library.is_none() {
                    // Режим «по тегу» (этап 7a): выбран тег → список галерей
                    // с тегом; флаг сбрасывается после создания.
                    let tag = self.pending_tag.take();
                    let api = self.api.clone();
                    let loader = self.loader.clone();
                    let popular = self.screen == Screen::Popular;
                    let library = cx.new(|cx| match tag {
                        Some((tag, filters)) => {
                            LibraryView::tagged(window, cx, api, loader, tag, filters)
                        }
                        None if popular => LibraryView::popular(window, cx, api, loader),
                        None => LibraryView::new(window, cx, api, loader),
                    });
                    library.update(cx, |view, _| {
                        view.set_back_enabled(!self.history.is_empty())
                    });
                    cx.observe(&library, Self::on_library_notify).detach();
                    self.library = Some(library);
                    self.sync_followed(cx);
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
            Screen::Settings => div()
                .size_full()
                .child(self.settings.clone().expect("settings set")),
            Screen::Profile => gpui_component::v_flex()
                .size_full()
                .child(
                    ui::components::screen_header().child(ui::components::section_heading(
                        ui::components::back_button("profile-back")
                            .on_click(cx.listener(|this, _, _, cx| this.back(cx))),
                        i18n::tr("Профиль"),
                    )),
                )
                .child(
                    div()
                        .id("app-profile-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(self.profile.clone().expect("profile set")),
                ),
            Screen::Tags => div()
                .size_full()
                .child(self.tags.clone().expect("tags set")),
            Screen::Saved => div()
                .size_full()
                .child(self.saved.clone().expect("saved set")),
            Screen::Followed => div()
                .size_full()
                .child(self.followed.clone().expect("followed set")),
        };
        let transition_name = match self.screen {
            Screen::Boot => "boot",
            Screen::Onboarding => "onboarding",
            Screen::StorageChoice => "storage-choice",
            Screen::FirstConnection => "first-connection",
            Screen::Library => "library",
            Screen::Popular => "popular",
            Screen::Details => "details",
            Screen::Reader => "reader",
            Screen::Settings => "settings",
            Screen::Profile => "profile",
            Screen::Tags => "tags",
            Screen::Saved => "saved",
            Screen::Followed => "followed",
        };
        let content = if self.animations_enabled {
            content
                .with_animation(
                    format!("app-screen-transition-{transition_name}"),
                    Animation::new(std::time::Duration::from_millis(180)),
                    |element, progress| element.opacity(progress),
                )
                .into_any_element()
        } else {
            content.into_any_element()
        };
        let reader = self.screen == Screen::Reader;
        let reading_focus = reader
            && self
                .reader
                .as_ref()
                .is_some_and(|view| view.read(cx).reading_focus());
        let palette = if reading_focus {
            ui::reader::reading_palette()
        } else {
            ui::theme::current_palette(cx)
        };
        let position = match self.screen {
            Screen::Boot => i18n::tr("Проверка хранилища"),
            Screen::Onboarding => i18n::tr("Первый запуск"),
            Screen::StorageChoice => i18n::tr("Хранилище ключа"),
            Screen::FirstConnection => i18n::tr("Подключение"),
            Screen::Library => self
                .library
                .as_ref()
                .map(|view| view.read(cx).window_title(cx))
                .unwrap_or_else(|| i18n::tr("Каталог")),
            Screen::Popular => i18n::tr("Популярно сейчас"),
            Screen::Details => self
                .details
                .as_ref()
                .map(|view| view.read(cx).window_title())
                .unwrap_or_else(|| i18n::tr("Страница работы")),
            Screen::Reader => self
                .reader
                .as_ref()
                .map(|view| view.read(cx).window_title())
                .unwrap_or_else(|| i18n::tr("Ридер")),
            Screen::Settings => i18n::tr("Настройки"),
            Screen::Profile => i18n::tr("Профиль"),
            Screen::Tags => self
                .tags
                .as_ref()
                .map(|view| view.read(cx).window_title())
                .unwrap_or_else(|| i18n::tr("Теги")),
            Screen::Saved => self
                .saved
                .as_ref()
                .map(|view| view.read(cx).mode().title().to_string())
                .unwrap_or_else(|| i18n::tr("Библиотека")),
            Screen::Followed => i18n::tr("Подписки"),
        };
        let download_progress = self.downloads.read(cx).progress();
        let title = download_progress.map_or_else(
            || format!("nh-rs · {position}"),
            |(done, total)| {
                format!(
                    "nh-rs · {position} · {} {done}/{total}",
                    i18n::tr("Скачивание")
                )
            },
        );
        window.set_window_title(&title);
        div()
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.back(cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.go_forward(cx);
                }),
            )
            .flex()
            .size_full()
            .bg(palette.background)
            .text_color(palette.text)
            .when(home_enabled && !reader && self.account_key.is_some(), |e| {
                e.child(self.sidebar(window, cx))
            })
            .when(reader, |e| {
                let style_button =
                    |button| ui::reader::style_reading_button(button, reading_focus, cx);
                e.flex_col().child(
                    ui::components::screen_header()
                        .pb_2()
                        .flex_wrap()
                        .bg(if reading_focus {
                            palette.elevated
                        } else {
                            palette.surface
                        })
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(style_button(
                                    ui::components::back_button("reader-back")
                                        .on_click(cx.listener(|this, _, _, cx| this.back(cx))),
                                ))
                                .child(style_button(
                                    Button::new("reader-home")
                                        .label(i18n::tr_static("На главную"))
                                        .on_click(cx.listener(|this, _, _, cx| this.go_home(cx))),
                                )),
                        )
                        .child(style_button(
                            Button::new("reader-focus")
                                .label(i18n::tr_static(if reading_focus {
                                    "Выйти из режима чтения"
                                } else {
                                    "Режим чтения"
                                }))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(reader) = &this.reader {
                                        reader.update(cx, |view, cx| view.toggle_reading_focus(cx));
                                    }
                                })),
                        )),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .child(content),
            )
    }
}

fn main() {
    #[cfg(windows)]
    updates::clean_backup();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();

    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(move |cx| {
            ui::theme::init_components(cx);
            cx.set_app_identity(desktop::APP_ID, "nh-rs");
            // Тема из settings.toml до открытия окна (§9, этап 6): палитра
            // в глобаль + виджеты gpui-component. До открытия окон нет —
            // `Theme::change` просто применит режим.
            let settings = Settings::load();
            i18n::set_language(settings.language);
            gpui_component::Theme::change(theme_mode(settings.theme), None, cx);
            cx.set_reduce_motion(!settings.animations_enabled);
            set_palette(Palette::selected(settings.theme), cx);
            ui::scale::apply(settings.ui_scale, cx);
            desktop::Desktop::start(&settings, cx);
        });
}
