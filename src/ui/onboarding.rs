//! Модуль экранов Onboarding (§6, §6.2 `AGENTS.md`).
//!
//! Экраны этапа 2:
//! - [`OnboardingView`] — ввод API-ключа (маскированный ввод) и проверка
//!   `GET /user/profile` на `MockMangaApi`; для бэкенда `passphrase_file`
//!   дополнительно запрашивает парольную фразу (дважды, §6.2) и предлагает
//!   «Забыл пароль» (удаление файла `api-key.age`);
//! - [`StorageChoiceView`] — выбор хранилища при ошибке keyring (§6.2):
//!   «Повторить» / «Зашифрованный файл» / «Не сохранять». Выбор применяет
//!   [`crate::ui`] потребитель: записывает `secret_backend` в `settings.toml`
//!   и пересоздаёт Onboarding с новым бэкендом.
//!
//! Все операции с хранилищем (keyring, age) — блокирующие; UI запускает их
//! через `cx.spawn` + фоновый executor и показывает индикатор (раздел 7).
//!
//! Поля ввода создаются лениво в `render` (нужен `&mut Window`), поэтому
//! [`OnboardingView::new`] не зависит от окна и экран можно пересоздать
//! при смене бэкенда.

use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use secrecy::SecretString;

use crate::api::MangaApi;
use crate::api::mock::{MockBackend, MockMangaApi};
use crate::secrets::{self, SecretStore, SecretsError, SessionStore};
use crate::settings::SecretBackend;

/// Результат попытки onboarding (для отображения и реакции корневого вида).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingOutcome {
    /// Ключ сохранён, переход в приложение (этап 3: Library).
    KeySaved,
    /// Неверный ключ (401/403).
    InvalidKey,
    /// Сеть недоступна — ключ не сохранён (§6).
    NetworkError,
    /// Хранилище недоступно — показать выбор хранилища (§6.2).
    StorageUnavailable,
    /// Парольная фраза слишком короткая (§6.2: минимум 8 символов).
    PassphraseInvalid,
    /// Парольные фразы не совпадают (§6.2: ввод дважды).
    PassphraseMismatch,
    /// Файл `api-key.age` удалён кнопкой «Забыл пароль» (§6.2).
    FileDeleted,
}

/// Экран Onboarding: ввод API-ключа.
pub struct OnboardingView {
    api: std::sync::Arc<MockMangaApi>,
    /// Поле API-ключа (создаётся лениво в `render`).
    key_input: Option<Entity<InputState>>,
    /// Поле парольной фразы (только для бэкенда passphrase_file, §6.2).
    #[cfg(target_os = "linux")]
    passphrase_input: Option<Entity<InputState>>,
    /// Подтверждение парольной фразы (ввод дважды, §6.2).
    #[cfg(target_os = "linux")]
    passphrase_confirm: Option<Entity<InputState>>,
    /// Индикатор «выполняется проверка…» (блокирующая операция).
    busy: bool,
    /// Последний результат для отображения.
    outcome: Option<OnboardingOutcome>,
}

impl OnboardingView {
    /// Создаёт экран для указанного бэкенда. Поля ввода создаются лениво
    /// в [`Render::render`] — окно на этом шаге не нужно.
    pub fn new(_cx: &mut Context<Self>, api: std::sync::Arc<MockMangaApi>) -> Self {
        Self {
            api,
            key_input: None,
            #[cfg(target_os = "linux")]
            passphrase_input: None,
            #[cfg(target_os = "linux")]
            passphrase_confirm: None,
            busy: false,
            outcome: None,
        }
    }

    /// Последний результат (для корневого вида: переход к выбору хранилища).
    pub fn outcome(&self) -> Option<OnboardingOutcome> {
        self.outcome
    }

    /// Создаёт поля ввода при первом render (нужен `&mut Window`).
    fn ensure_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.key_input.is_none() {
            self.key_input = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .placeholder("API key")
            }));
        }
        #[cfg(target_os = "linux")]
        if self.passphrase_input.is_none() && self.api.backend() == MockBackend::PassphraseFile {
            self.passphrase_input = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .placeholder(format!(
                        "Парольная фраза (мин. {} симв., рекомендуется {}+)",
                        secrets::passphrase_file::MIN_PASSPHRASE_LEN,
                        secrets::passphrase_file::RECOMMENDED_PASSPHRASE_LEN
                    ))
            }));
            self.passphrase_confirm = Some(cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .placeholder("Повторите парольную фразу")
            }));
        }
    }

    /// Запускает проверку и сохранение ключа в фоне.
    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(key_input) = &self.key_input else {
            return;
        };

        // Валидация парольной фразы до expensive-операций (§6.2).
        #[cfg(target_os = "linux")]
        if self.api.backend() == MockBackend::PassphraseFile {
            let phrase = self
                .passphrase_input
                .as_ref()
                .map(|entity| entity.read(cx).value().to_string())
                .unwrap_or_default();
            let confirm = self
                .passphrase_confirm
                .as_ref()
                .map(|entity| entity.read(cx).value().to_string())
                .unwrap_or_default();
            if phrase.chars().count() < secrets::passphrase_file::MIN_PASSPHRASE_LEN {
                self.outcome = Some(OnboardingOutcome::PassphraseInvalid);
                cx.notify();
                return;
            }
            if phrase != confirm {
                self.outcome = Some(OnboardingOutcome::PassphraseMismatch);
                cx.notify();
                return;
            }
        }

        self.busy = true;
        self.outcome = None;
        cx.notify();

        let key = SecretString::from(key_input.read(cx).value().to_string());
        let api = self.api.clone();

        #[cfg(target_os = "linux")]
        let passphrase = if self.api.backend() == MockBackend::PassphraseFile {
            self.passphrase_input
                .as_ref()
                .map(|entity| SecretString::from(entity.read(cx).value().to_string()))
        } else {
            None
        };

        cx.spawn(async move |this, cx| {
            // Проверка ключа (mock — синхронная, но обёрнута для единообразия).
            let valid = match api.validate_key(&key).await {
                Ok(valid) => valid,
                Err(crate::api::ApiError::Network(_)) => {
                    this.update(cx, |view, cx| {
                        view.busy = false;
                        view.outcome = Some(OnboardingOutcome::NetworkError);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
                Err(_) => {
                    this.update(cx, |view, cx| {
                        view.busy = false;
                        view.outcome = Some(OnboardingOutcome::InvalidKey);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };

            if !valid {
                this.update(cx, |view, cx| {
                    view.busy = false;
                    view.outcome = Some(OnboardingOutcome::InvalidKey);
                    cx.notify();
                })
                .ok();
                return;
            }

            // Сохранение в хранилище (блокирующее — в фоне).
            let backend = match backend_for(&api) {
                Some(backend) => backend,
                None => {
                    this.update(cx, |view, cx| {
                        view.busy = false;
                        view.outcome = Some(OnboardingOutcome::StorageUnavailable);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };

            let save_result = match backend {
                SecretBackend::Keyring => {
                    let store = secrets::store_for_backend(SecretBackend::Keyring);
                    match store {
                        Some(store) => store.set(&key),
                        None => Err(SecretsError::StorageUnavailable),
                    }
                }
                #[cfg(target_os = "linux")]
                SecretBackend::PassphraseFile => {
                    let Some(passphrase) = passphrase else {
                        this.update(cx, |view, cx| {
                            view.busy = false;
                            view.outcome = Some(OnboardingOutcome::StorageUnavailable);
                            cx.notify();
                        })
                        .ok();
                        return;
                    };
                    match secrets::passphrase_file::session_from_default(passphrase) {
                        Ok(session) => session.set(&key),
                        Err(err) => Err(err),
                    }
                }
                // Вне Linux passphrase_file недоступен (§6.2); `backend_for`
                // сюда этот бэкенд не вернёт, но match должен быть полным.
                #[cfg(not(target_os = "linux"))]
                SecretBackend::PassphraseFile => Err(SecretsError::StorageUnavailable),
                SecretBackend::Session => {
                    let store = SessionStore::new();
                    store.set(&key)
                }
            };

            match save_result {
                Ok(()) => {
                    this.update(cx, |view, cx| {
                        view.busy = false;
                        view.outcome = Some(OnboardingOutcome::KeySaved);
                        cx.notify();
                    })
                    .ok();
                }
                Err(SecretsError::StorageUnavailable) => {
                    this.update(cx, |view, cx| {
                        view.busy = false;
                        view.outcome = Some(OnboardingOutcome::StorageUnavailable);
                        cx.notify();
                    })
                    .ok();
                }
                Err(SecretsError::PassphraseTooShort) => {
                    this.update(cx, |view, cx| {
                        view.busy = false;
                        view.outcome = Some(OnboardingOutcome::PassphraseInvalid);
                        cx.notify();
                    })
                    .ok();
                }
                Err(_) => {
                    this.update(cx, |view, cx| {
                        view.busy = false;
                        view.outcome = Some(OnboardingOutcome::StorageUnavailable);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// «Забыл пароль» (§6.2): удалить файл ключа и очистить поля.
    ///
    /// Поля обнуляются сбросом сущностей: [`ensure_inputs`](Self::ensure_inputs)
    /// пересоздаст их пустыми при следующем render.
    #[cfg(target_os = "linux")]
    fn forgot_password(&mut self, cx: &mut Context<Self>) {
        match secrets::passphrase_file::PassphraseFileStore::new() {
            Some(store) => {
                if let Err(err) = store.delete_file() {
                    tracing::warn!(%err, "не удалось удалить api-key.age");
                }
            }
            None => tracing::warn!("каталог данных недоступен — файл ключа не найден"),
        }
        // Пользователь вводит ключ заново (§6.2): поля очищаются.
        self.key_input = None;
        self.passphrase_input = None;
        self.passphrase_confirm = None;
        self.outcome = Some(OnboardingOutcome::FileDeleted);
        cx.notify();
    }
}

/// Определяет бэкенд по mock-клиенту.
fn backend_for(api: &MockMangaApi) -> Option<SecretBackend> {
    match api.backend() {
        MockBackend::Keyring => Some(SecretBackend::Keyring),
        #[cfg(target_os = "linux")]
        MockBackend::PassphraseFile => Some(SecretBackend::PassphraseFile),
        // Вне Linux passphrase_file недоступен (§6.2 — только Linux).
        #[cfg(not(target_os = "linux"))]
        MockBackend::PassphraseFile => None,
        MockBackend::Session => Some(SecretBackend::Session),
    }
}

impl Render for OnboardingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_inputs(window, cx);

        let mut view = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_lg().child("nh-rs — Onboarding"))
            .child(div().text_sm().child("Введите API-ключ для входа"));
        if let Some(entity) = &self.key_input {
            view = view.child(div().w(px(320.)).child(Input::new(entity)));
        }
        #[cfg(target_os = "linux")]
        {
            if self.api.backend() == MockBackend::PassphraseFile {
                view = view
                    .child(
                        div()
                            .text_sm()
                            .w(px(360.))
                            .child("Защита файла целиком зависит от стойкости вашего пароля. Восстановить фразу нельзя."),
                    );
                if let Some(entity) = &self.passphrase_input {
                    view = view.child(div().w(px(320.)).child(Input::new(entity)));
                }
                if let Some(entity) = &self.passphrase_confirm {
                    view = view.child(div().w(px(320.)).child(Input::new(entity)));
                }
                view = view.child(
                    Button::new("onboarding-forgot")
                        .label("Забыл пароль")
                        .on_click(cx.listener(|this, _, _, cx| this.forgot_password(cx))),
                );
            }
        }

        view.child(
            Button::new("onboarding-check")
                .primary()
                .label(if self.busy {
                    "Проверка…"
                } else {
                    "Проверить и сохранить"
                })
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
        )
        .when_some(self.outcome, |el, outcome| {
            let (text, color): (String, u32) = match outcome {
                OnboardingOutcome::KeySaved => ("Ключ сохранён".into(), 0x3DDC97u32),
                OnboardingOutcome::InvalidKey => ("Неверный ключ".into(), 0xFF4D4Du32),
                OnboardingOutcome::NetworkError => {
                    ("Сеть недоступна. Ключ не сохранён.".into(), 0xFF4D4Du32)
                }
                OnboardingOutcome::StorageUnavailable => (
                    "Системное хранилище недоступно. Выберите вариант хранения.".into(),
                    0xFF4D4Du32,
                ),
                OnboardingOutcome::PassphraseInvalid => (
                    format!(
                        "Парольная фраза слишком короткая (минимум {} символов).",
                        secrets::passphrase_file::MIN_PASSPHRASE_LEN
                    ),
                    0xFF4D4Du32,
                ),
                OnboardingOutcome::PassphraseMismatch => {
                    ("Парольные фразы не совпадают".into(), 0xFF4D4Du32)
                }
                OnboardingOutcome::FileDeleted => (
                    "Файл ключа удалён. Введите API-ключ заново.".into(),
                    0xA8A8A8u32,
                ),
            };
            el.child(div().text_sm().text_color(rgb(color)).child(text))
        })
    }
}

/// Экран выбора хранилища при недоступном keyring (§6.2).
///
/// Кнопки только фиксируют [`choice`](Self::choice); потребитель (AppView)
/// наблюдает за сущностью, применяет выбор (запись в `settings.toml`,
/// пересоздание Onboarding) и забирает значение через `take`.
pub struct StorageChoiceView {
    /// Выбранный вариант (потребитель забирает через `take`).
    pub choice: Option<SecretBackend>,
}

impl StorageChoiceView {
    /// Создаёт экран выбора.
    pub fn new() -> Self {
        Self { choice: None }
    }
}

impl Render for StorageChoiceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_lg().child("Хранилище недоступно"))
            .child(
                div()
                    .text_sm()
                    .w(px(360.))
                    .child("Не найдено системное хранилище паролей. Запустите gnome-keyring или KWallet либо выберите другой вариант."),
            )
            .child(
                Button::new("storage-retry")
                    .primary()
                    .label("Повторить")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice = Some(SecretBackend::Keyring);
                        cx.notify();
                    })),
            )
            .when(cfg!(target_os = "linux"), |el| {
                el.child(
                    Button::new("storage-passphrase")
                        .label("Зашифрованный файл с паролем")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.choice = Some(SecretBackend::PassphraseFile);
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new("storage-session")
                    .label("Не сохранять")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice = Some(SecretBackend::Session);
                        cx.notify();
                    })),
            )
    }
}
