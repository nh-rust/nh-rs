//! nh-rs — desktop manga viewer for the nhentai API (Rust + GPUI).
//!
//! Этап 7a: теги и навигация (§3, §12 `AGENTS.md`). Экраны:
//! - Onboarding (§6/§6.2): ввод API-ключа, проверка `GET /user/profile`,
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
#![allow(dead_code)] // Этапы 3–10: код добавляется наперёд и подключается по этапам.

use std::sync::Arc;

use gpui::prelude::*;
use gpui::*;
use gpui_component::Root;
use gpui_component::button::Button;

mod api;
mod export;
mod images;
mod secrets;
mod settings;
mod store;
mod ui;

use crate::api::ApiHandle;
use crate::api::client::NhentaiClient;
use crate::api::mock::MockMangaApi;
use crate::api::models::{Gallery, Tag};
use crate::images::{DEFAULT_MEMORY_LIMIT_BYTES, ImageLoader, ImageLoaderHandle};
use crate::settings::{SecretBackend, Settings, ThemeSetting};
use crate::ui::details::DetailsView;
use crate::ui::followed::FollowedView;
use crate::ui::library::LibraryView;
use crate::ui::onboarding::{OnboardingOutcome, OnboardingView, StorageChoiceView};
use crate::ui::reader::ReaderView;
use crate::ui::saved::{SavedMode, SavedView};
use crate::ui::settings::SettingsView;
use crate::ui::tags::TagsView;
use crate::ui::theme::{Palette, set_palette};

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
    /// Тег для режима «по тегу» (этап 7a): при следующем показе Library
    /// создаётся через [`LibraryView::tagged`] и сбрасывается.
    pending_tag: Option<Tag>,
    /// Экран деталей (создаётся при открытии галереи).
    details: Option<Entity<DetailsView>>,
    /// Экран ридера (создаётся при открытии «Читать», этап 5).
    reader: Option<Entity<ReaderView>>,
    /// Экран настроек (создаётся по кнопке «Настройки», этап 6).
    settings: Option<Entity<SettingsView>>,
    /// Экран «Теги» (создаётся по кнопке «Теги», этап 7a).
    tags: Option<Entity<TagsView>>,
    /// Экран «Избранное / История» (создаётся по кнопкам Library, этап 8a).
    saved: Option<Entity<SavedView>>,
    /// Экран «Подписки» (создаётся по кнопке Library, этап 9b).
    followed: Option<Entity<FollowedView>>,
}

/// Экраны приложения (этапы 2–7).
enum Screen {
    /// Стартовое чтение ключа из keyring (§6 шаг 2).
    Boot,
    /// Ввод API-ключа.
    Onboarding,
    /// Выбор хранилища при ошибке keyring (§6.2).
    StorageChoice,
    /// Каталог галерей (этап 3); режим «по тегу» — этап 7a.
    Library,
    /// Страница тайтла (этап 3).
    Details,
    /// Чтение галереи (этап 5).
    Reader,
    /// Настройки: тема, смена ключа, выход (этап 6).
    Settings,
    /// Теги: авторы, группы, теги и т. п. (этап 7a).
    Tags,
    /// Избранное / история чтения (этап 8a, локальное хранилище).
    Saved,
    /// Подписки: отслеживаемые авторы и группы (этап 9b, локальное хранилище).
    Followed,
}

impl AppView {
    fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let api = build_api();
        let backend = effective_backend(settings.secret_backend);
        let onboarding = cx.new(|cx| OnboardingView::new(cx, api.clone(), backend, None));
        let storage_choice = cx.new(|_cx| StorageChoiceView::new());

        // Onboarding сообщил «хранилище недоступно» → экран выбора (§6.2).
        cx.observe(&onboarding, Self::on_onboarding_notify).detach();
        // Выбор хранилища зафиксирован → применить (§6.2: settings.toml + бэкенд).
        cx.observe(&storage_choice, Self::on_storage_choice_notify)
            .detach();

        let mut this = Self {
            api,
            loader: Arc::new(ImageLoader::new(DEFAULT_MEMORY_LIMIT_BYTES)),
            backend,
            screen: Screen::Onboarding,
            onboarding,
            storage_choice,
            library: None,
            pending_tag: None,
            details: None,
            reader: None,
            settings: None,
            tags: None,
            saved: None,
            followed: None,
        };
        // Стартовая проверка (§6 шаг 2): только keyring-бэкенд опрашивает
        // хранилище (блокирующий D-Bus / Credential Manager →
        // `background_executor`). Session и PassphraseFile — сразу
        // Onboarding (фразу пользователь вводит сам).
        if backend == SecretBackend::Keyring {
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
                match result {
                    Ok(Some(_)) => {
                        // Ключ есть — сразу каталог; валидация ленивая (§6):
                        // 401/403 с контент-экрана вернёт на Onboarding.
                        this.screen = Screen::Library;
                    }
                    Ok(None) => this.screen = Screen::Onboarding,
                    Err(err) => {
                        tracing::warn!(%err, "хранилище недоступно при старте");
                        this.screen = Screen::StorageChoice;
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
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
    fn reset_to_onboarding(&mut self, notice: Option<String>, cx: &mut Context<Self>) {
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
        let details = cx.new(|cx| DetailsView::new(self.api.clone(), self.loader.clone(), id, cx));
        // «Назад» на экране деталей → notify → возвращаемся в Library.
        cx.observe(&details, Self::on_details_notify).detach();
        self.details = Some(details);
        self.screen = Screen::Details;
        cx.notify();
    }

    /// Details сообщил «Назад» → экран Library; «Читать» → экран Reader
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
        if entity.read(cx).back_requested() {
            entity.update(cx, |view, _| {
                view.take_back();
            });
            this.screen = Screen::Library;
            cx.notify();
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
            if let Some(gallery) = entity.read(cx).loaded_gallery() {
                this.open_reader(gallery, start_page, cx);
            } else {
                tracing::warn!("«Читать» без загруженной галереи — пропущено");
            }
        }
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
            Some("Ключ не принят сервисом. Введите API-ключ заново.".into()),
            cx,
        );
    }

    /// Library сообщил запрос настроек, экрана «Теги» или «Избранное /
    /// История» (этап 6/7a/8a).
    fn on_library_notify(
        this: &mut AppView,
        _entity: Entity<LibraryView>,
        cx: &mut Context<AppView>,
    ) {
        let requested = this
            .library
            .as_ref()
            .is_some_and(|library| library.update(cx, |view, _| view.take_settings_request()));
        if requested {
            this.open_settings(cx);
            return;
        }
        let tags_requested = this
            .library
            .as_ref()
            .is_some_and(|library| library.update(cx, |view, _| view.take_tags_request()));
        if tags_requested {
            this.open_tags(cx);
            return;
        }
        // Избранное / история чтения (этап 8a): локальное хранилище.
        let saved_mode = this
            .library
            .as_ref()
            .and_then(|library| library.update(cx, |view, _| view.take_saved_request()));
        if let Some(mode) = saved_mode {
            this.open_saved(mode, cx);
            return;
        }
        // Подписки (этап 9b): отслеживаемые авторы и группы.
        let followed_requested = this
            .library
            .as_ref()
            .is_some_and(|library| library.update(cx, |view, _| view.take_followed_request()));
        if followed_requested {
            this.open_followed(cx);
        }
    }

    /// ListState сообщил notify: проверяем флаг «ключ отклонён» (ошибка
    /// запроса каталога/поиска, этап 6).
    fn on_list_notify(
        this: &mut AppView,
        list: Entity<gpui_component::list::ListState<crate::ui::library::GalleryDelegate>>,
        cx: &mut Context<AppView>,
    ) {
        let rejected = list.update(cx, |list, _| list.delegate_mut().take_key_rejected());
        if rejected {
            this.on_key_rejected(cx);
        }
    }

    /// Открывает экран настроек (этапы 6–7b): тема, фильтры, смена ключа, выход.
    fn open_settings(&mut self, cx: &mut Context<Self>) {
        let theme = Settings::load().theme;
        let view = cx.new(|_cx| SettingsView::new(theme, self.backend));
        cx.observe(&view, Self::on_settings_notify).detach();
        self.settings = Some(view);
        self.screen = Screen::Settings;
        cx.notify();
    }

    /// Открывает экран «Теги» (этап 7a): авторы, группы, теги и т. п.
    fn open_tags(&mut self, cx: &mut Context<Self>) {
        let tags = cx.new(|cx| TagsView::new(self.api.clone(), cx));
        cx.observe(&tags, Self::on_tags_notify).detach();
        self.tags = Some(tags);
        self.screen = Screen::Tags;
        cx.notify();
    }

    /// Открывает экран «Избранное / История» (этап 8a): данные — локальное
    /// хранилище ([`crate::store`]), экран читает его при создании.
    fn open_saved(&mut self, mode: SavedMode, cx: &mut Context<Self>) {
        let saved = cx.new(|_cx| SavedView::new(mode));
        cx.observe(&saved, Self::on_saved_notify).detach();
        self.saved = Some(saved);
        self.screen = Screen::Saved;
        cx.notify();
    }

    /// Открывает экран «Подписки» (этап 9b): отслеживаемые авторы и группы —
    /// локальное хранилище ([`crate::store`]), экран читает его при создании.
    fn open_followed(&mut self, cx: &mut Context<Self>) {
        let followed = cx.new(|_cx| FollowedView::new());
        cx.observe(&followed, Self::on_followed_notify).detach();
        self.followed = Some(followed);
        self.screen = Screen::Followed;
        cx.notify();
    }

    /// Подписки сообщил действие: выбор тега / возврат.
    fn on_followed_notify(
        this: &mut AppView,
        entity: Entity<FollowedView>,
        cx: &mut Context<AppView>,
    ) {
        // Клик по подписке → галереи с тегом (этап 9b, ручной просмотр).
        if let Some(tag) = entity.update(cx, |view, _| view.take_tag_selected()) {
            this.open_tagged_library(tag, cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.screen = if this.library.is_some() {
                Screen::Library
            } else {
                Screen::Onboarding
            };
            cx.notify();
        }
    }

    /// Saved сообщил действие: выбор галереи / возврат.
    fn on_saved_notify(this: &mut AppView, entity: Entity<SavedView>, cx: &mut Context<AppView>) {
        if let Some(id) = entity.update(cx, |view, _| view.take_open()) {
            this.open_gallery(id, cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.screen = if this.library.is_some() {
                Screen::Library
            } else {
                Screen::Onboarding
            };
            cx.notify();
        }
    }

    /// «Теги» сообщил действие: выбор тега / возврат / отклонённый ключ.
    fn on_tags_notify(this: &mut AppView, entity: Entity<TagsView>, cx: &mut Context<AppView>) {
        if entity.update(cx, |view, _| view.take_key_rejected()) {
            this.on_key_rejected(cx);
            return;
        }
        // Клик по тегу → галереи с тегом (этап 7a).
        if let Some(tag) = entity.update(cx, |view, _| view.take_tag_selected()) {
            this.open_tagged_library(tag, cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.screen = if this.library.is_some() {
                Screen::Library
            } else {
                Screen::Onboarding
            };
            cx.notify();
        }
    }

    /// Открывает Library в режиме «по тегу» (этап 7a): галереи с тегом
    /// (`GET /galleries/tagged`). Текущий экран каталога сбрасывается —
    /// «Назад» из деталей вернётся к списку по тегу.
    fn open_tagged_library(&mut self, tag: Tag, cx: &mut Context<Self>) {
        self.pending_tag = Some(tag);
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
            this.apply_theme(pick, cx);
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
        if entity.update(cx, |view, _| view.take_change_key()) {
            // Смена ключа (§6): повтор Onboarding; сохранение перезапишет
            // запись в хранилище.
            this.reset_to_onboarding(Some("Введите новый API-ключ.".into()), cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_logout()) {
            this.logout(cx);
            return;
        }
        if entity.update(cx, |view, _| view.take_back()) {
            this.screen = if this.library.is_some() {
                Screen::Library
            } else {
                Screen::Onboarding
            };
            cx.notify();
        }
    }

    /// «Выйти» (§6): удалить ключ согласно бэкенду (в фоне, §7) и показать
    /// Onboarding. Сессионный ключ затирается при drop — удаление не нужно.
    fn logout(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend;
        cx.background_executor()
            .spawn(async move {
                secrets::delete_stored_key(backend);
            })
            .detach();
        self.reset_to_onboarding(Some("Вы вышли. Введите API-ключ заново.".into()), cx);
    }

    /// Применяет тему (§9, этап 6): палитра в глобаль + виджеты
    /// gpui-component + запись в `settings.toml`. Экраны не пересоздаются:
    /// палитра читается из глобали в `render`, [`gpui_component::Theme::change`]
    /// перерисовывает все окна.
    fn apply_theme(&mut self, setting: ThemeSetting, cx: &mut Context<Self>) {
        let mut settings = Settings::load();
        settings.theme = setting;
        if let Err(err) = settings.save() {
            tracing::warn!(%err, "не удалось записать settings.toml — тема не переживёт перезапуск");
        }
        set_palette(Palette::for_setting(setting), cx);
        gpui_component::Theme::change(theme_mode(setting), None, cx);
        cx.notify();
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
        let reader = cx.new(|cx| {
            ReaderView::new(
                gallery,
                loader,
                start,
                settings.reader_mode,
                settings.reader_rtl,
                cx,
            )
        });
        // «Назад» в ридере → notify → возвращаемся на Details (сущность
        // ридера сбрасываем: список страниц при следующем открытии
        // перечитывается из кэша загрузчика).
        cx.observe(&reader, Self::on_reader_notify).detach();
        self.reader = Some(reader);
        self.screen = Screen::Reader;
        cx.notify();
    }

    /// Reader сообщил «Назад» → экран Details; посещённая страница
    /// фиксируется в истории чтения (этап 8a: файловый ввод-вывод — в
    /// `background_executor`, §7).
    fn on_reader_notify(this: &mut AppView, entity: Entity<ReaderView>, cx: &mut Context<AppView>) {
        if entity.read(cx).back_requested() {
            let entry = entity.read(cx).history_entry();
            entity.update(cx, |view, _| {
                view.take_back();
            });
            cx.background_executor()
                .spawn(async move {
                    let (id, title, num_pages, last_page) = entry;
                    if let Err(err) = store::record_reading(id, &title, num_pages, last_page) {
                        tracing::warn!(%err, "не удалось записать историю чтения");
                    }
                })
                .detach();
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

/// Тема §9 → [`gpui_component::ThemeMode`] (виджеты gpui-component).
fn theme_mode(setting: ThemeSetting) -> gpui_component::ThemeMode {
    match setting {
        ThemeSetting::Dark => gpui_component::ThemeMode::Dark,
        ThemeSetting::Light => gpui_component::ThemeMode::Light,
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.screen {
            Screen::Boot => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(div().text_sm().child("Проверка сохранённого ключа…")),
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
                    // Режим «по тегу» (этап 7a): выбран тег → список галерей
                    // с тегом; флаг сбрасывается после создания.
                    let tag = self.pending_tag.take();
                    let api = self.api.clone();
                    let loader = self.loader.clone();
                    let library = cx.new(|cx| match tag {
                        Some(tag) => LibraryView::tagged(window, cx, api, loader, tag),
                        None => LibraryView::new(window, cx, api, loader),
                    });
                    // Кнопки «Теги» / «Настройки» (этап 6/7a).
                    cx.observe(&library, Self::on_library_notify).detach();
                    // Открытие галереи (клик/Enter) → экран Details.
                    let list = library.read(cx).list().clone();
                    cx.subscribe(&list, Self::on_list_event).detach();
                    // Ленивая валидация ключа (§6, этап 6): 401/403 в списке.
                    cx.observe(&list, Self::on_list_notify).detach();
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
            Screen::Settings => div()
                .size_full()
                .child(self.settings.clone().expect("settings set")),
            Screen::Tags => div()
                .size_full()
                .child(self.tags.clone().expect("tags set")),
            Screen::Saved => div()
                .size_full()
                .child(self.saved.clone().expect("saved set")),
            Screen::Followed => div()
                .size_full()
                .child(self.followed.clone().expect("followed set")),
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
                this.open_gallery(gallery.id, cx);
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
            // Тема из settings.toml до открытия окна (§9, этап 6): палитра
            // в глобаль + виджеты gpui-component. До открытия окон нет —
            // `Theme::change` просто применит режим.
            let settings = Settings::load();
            set_palette(Palette::for_setting(settings.theme), cx);
            gpui_component::Theme::change(theme_mode(settings.theme), None, cx);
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
