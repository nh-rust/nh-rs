//! nh-rs — desktop manga viewer for the nhentai API (Rust + GPUI).
//!
//! Этап 2: Onboarding — ввод и проверка API-ключа на `MockMangaApi`,
//! сохранение в выбранное хранилище (keyring / passphrase_file / session).
//! Экраны: §6, §6.2 `AGENTS.md`.
//!
//! Потоки экранов:
//! - Onboarding → (хранилище недоступно) → StorageChoice;
//! - StorageChoice → выбор записывается в `settings.toml` (§6.2) →
//!   Onboarding пересоздаётся с новым бэкендом.
#![allow(dead_code)] // Этапы 3–10: код добавляется наперёд и подключается по этапам.

use gpui::prelude::*;
use gpui::*;
use gpui_component::Root;
use gpui_component::button::Button;

mod api;
mod secrets;
mod settings;
mod ui;

use crate::api::mock::{MockBackend, MockMangaApi, arc_mock};
use crate::settings::{SecretBackend, Settings};
use crate::ui::onboarding::{OnboardingOutcome, OnboardingView, StorageChoiceView};

/// Корневой вид приложения: переключает экраны Onboarding / выбор хранилища.
struct AppView {
    #[allow(dead_code)] // Этап 3: API нужен экранам Library/Details.
    api: std::sync::Arc<MockMangaApi>,
    screen: Screen,
    onboarding: Entity<OnboardingView>,
    storage_choice: Entity<StorageChoiceView>,
}

/// Экраны приложения (этап 2).
enum Screen {
    /// Ввод API-ключа.
    Onboarding,
    /// Выбор хранилища при ошибке keyring (§6.2).
    StorageChoice,
}

impl AppView {
    fn new(cx: &mut Context<Self>) -> Self {
        let settings = Settings::load();
        let api = arc_mock(mock_backend_for(settings.secret_backend));
        let onboarding = cx.new(|cx| OnboardingView::new(cx, api.clone()));
        let storage_choice = cx.new(|_cx| StorageChoiceView::new());

        // Onboarding сообщил «хранилище недоступно» → экран выбора (§6.2).
        cx.observe(&onboarding, Self::on_onboarding_notify).detach();
        // Выбор хранилища зафиксирован → применить (§6.2: settings.toml + бэкенд).
        cx.observe(&storage_choice, Self::on_storage_choice_notify)
            .detach();

        Self {
            api,
            screen: Screen::Onboarding,
            onboarding,
            storage_choice,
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
    /// и пересоздаёт Onboarding с новым бэкендом (§6.2).
    fn apply_backend(&mut self, backend: SecretBackend, cx: &mut Context<Self>) {
        let mut settings = Settings::load();
        settings.secret_backend = backend;
        if let Err(err) = settings.save() {
            tracing::warn!(%err, "не удалось записать settings.toml — выбор не переживёт перезапуск");
        }

        let api = arc_mock(mock_backend_for(backend));
        self.api = api.clone();
        self.onboarding = cx.new(|cx| OnboardingView::new(cx, api));
        // Наблюдатель старого экрана отвязался вместе с сущностью;
        // подписываемся на новый.
        cx.observe(&self.onboarding, Self::on_onboarding_notify)
            .detach();

        self.screen = Screen::Onboarding;
        cx.notify();
    }
}

/// Mock-бэкенд по выбору из настроек.
///
/// Вне Linux `passphrase_file` недоступен (§6.2): если он вдруг попал в
/// настройки (битый файл), используем session-бэкенд — он всегда доступен.
fn mock_backend_for(backend: SecretBackend) -> MockBackend {
    match backend {
        SecretBackend::Keyring => MockBackend::Keyring,
        #[cfg(target_os = "linux")]
        SecretBackend::PassphraseFile => MockBackend::PassphraseFile,
        #[cfg(not(target_os = "linux"))]
        SecretBackend::PassphraseFile => MockBackend::Session,
        SecretBackend::Session => MockBackend::Session,
    }
}

impl Render for AppView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                    window_bounds: Some(WindowBounds::centered(None, size(px(480.), px(420.)), cx)),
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
