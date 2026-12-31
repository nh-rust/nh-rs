//! Модуль экранов Onboarding (§6, §6.2 `AGENTS.md`).
//!
//! Экраны этапа 2 (с этапа 4 — поверх [`MangaApi`](crate::api::MangaApi),
//! реального клиента или мока):
//! - [`OnboardingView`] — ввод API-ключа (маскированный ввод) и проверка
//!   `GET /user` через API; для бэкенда `passphrase_file`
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

#[cfg(target_os = "linux")]
use crate::ui::i18n::tr_format;
use crate::ui::i18n::{tr, tr_static};
use gpui::prelude::*;
use gpui::*;
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use secrecy::SecretString;
use std::sync::{Arc, LazyLock};

use crate::api::{ApiError, ApiHandle};
use crate::secrets::{self, SecretStore, SecretsError, SessionStore};
use crate::settings::{LanguageSetting, SecretBackend, Settings};
use crate::ui::input as input_behavior;
use crate::ui::theme::current_palette;

static ONBOARDING_LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../assets/logo.png").to_vec(),
    ))
});

/// Результат попытки onboarding (для отображения и реакции корневого вида).
#[derive(Debug)]
pub enum OnboardingOutcome {
    /// Ключ сохранён, переход в приложение (этап 3: Library).
    KeySaved,
    /// Неверный ключ (401/403).
    InvalidKey,
    /// Сеть недоступна — ключ не сохранён (§6).
    NetworkError,
    /// Другая ошибка проверки — показываем безопасное сообщение API-слоя.
    ValidationError(ApiError),
    /// Хранилище недоступно — показать выбор хранилища (§6.2).
    StorageUnavailable,
    /// Парольная фраза слишком короткая (§6.2: минимум 8 символов).
    #[cfg(target_os = "linux")]
    PassphraseInvalid,
    /// Парольные фразы не совпадают (§6.2: ввод дважды).
    #[cfg(target_os = "linux")]
    PassphraseMismatch,
    /// Файл `api-key.age` удалён кнопкой «Забыл пароль» (§6.2).
    #[cfg(target_os = "linux")]
    FileDeleted,
}

impl OnboardingOutcome {
    fn validation_failure(result: Result<bool, ApiError>) -> Option<Self> {
        match result {
            Ok(true) => None,
            Ok(false) | Err(ApiError::Unauthorized(_)) => Some(Self::InvalidKey),
            Err(ApiError::Network(_)) => Some(Self::NetworkError),
            Err(err) => Some(Self::ValidationError(err)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Removal {
    Idle,
    Pending,
    Failed,
}

/// Экран Onboarding: ввод API-ключа.
pub struct OnboardingView {
    api: ApiHandle,
    /// Бэкенд хранения ключа (эффективный: AppView применяет
    /// `effective_backend` при создании экрана — на не-Linux
    /// `passphrase_file` уже заменён на `session`).
    backend: SecretBackend,
    /// Сообщение-уведомление над полем ввода (этап 6): «ключ не принят
    /// сервисом», «вы вышли» и т. п. AppView передаёт при пересоздании
    /// экрана.
    notice: Option<&'static str>,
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
    saved_key: Option<SecretString>,
    removal: Removal,
    language_pick: Option<LanguageSetting>,
    suggest_system_language: bool,
}

impl OnboardingView {
    pub(crate) fn busy(&self) -> bool {
        self.busy
    }

    /// Создаёт экран для указанного API и бэкенда. Поля ввода создаются
    /// лениво в [`Render::render`] — окно на этом шаге не нужно.
    ///
    /// `notice` — сообщение-уведомление (этап 6: ленивая валидация ключа,
    /// «Выйти», смена ключа); `None` — без уведомления.
    pub fn new(
        _cx: &mut Context<Self>,
        api: ApiHandle,
        backend: SecretBackend,
        notice: Option<&'static str>,
    ) -> Self {
        Self {
            api,
            backend,
            notice,
            key_input: None,
            #[cfg(target_os = "linux")]
            passphrase_input: None,
            #[cfg(target_os = "linux")]
            passphrase_confirm: None,
            busy: false,
            outcome: None,
            saved_key: None,
            removal: Removal::Idle,
            language_pick: None,
            suggest_system_language: {
                let language = Settings::load().language;
                language != LanguageSetting::System
                    && crate::ui::i18n::system_language() != crate::ui::i18n::current_language()
            },
        }
    }

    pub(crate) fn logout_pending(&self) -> bool {
        self.removal != Removal::Idle
    }

    pub(crate) fn removing_key(&self) -> bool {
        self.removal == Removal::Pending
    }

    /// Keep the original backend until deletion succeeds, including on retry.
    pub(crate) fn remove_key(
        &mut self,
        delete: fn(SecretBackend) -> Result<(), SecretsError>,
        cx: &mut Context<Self>,
    ) {
        if self.removing_key() {
            return;
        }
        self.removal = Removal::Pending;
        self.notice = None;
        cx.notify();
        let backend = self.backend;
        let task = cx
            .background_executor()
            .spawn(async move { delete(backend) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |view, cx| {
                match result {
                    Ok(()) => {
                        view.removal = Removal::Idle;
                        view.notice = Some("Вы вышли. Введите API-ключ заново.");
                    }
                    Err(_) => view.removal = Removal::Failed,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Последний результат (для корневого вида: переход к выбору хранилища).
    pub fn outcome(&self) -> Option<&OnboardingOutcome> {
        self.outcome.as_ref()
    }

    /// Передаёт проверенный ключ текущей сессии приложению.
    pub(crate) fn take_saved_key(&mut self) -> Option<SecretString> {
        self.saved_key.take()
    }

    pub(crate) fn take_language_pick(&mut self) -> Option<LanguageSetting> {
        self.language_pick.take()
    }

    fn pick_language(&mut self, language: LanguageSetting, cx: &mut Context<Self>) {
        self.language_pick = Some(language);
        self.suggest_system_language = false;
        cx.notify();
    }

    pub(crate) fn show_language_save_result(&mut self, saved: bool, cx: &mut Context<Self>) {
        self.notice = Some(if saved {
            "Язык интерфейса изменён."
        } else {
            "Язык изменён, но не удалось сохранить настройку."
        });
        cx.notify();
    }

    /// Создаёт поля ввода при первом render (нужен `&mut Window`).
    fn ensure_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.key_input.is_none() {
            let input = cx.new(|cx| InputState::new(window, cx).masked(true));
            input_behavior::blur_on_enter(&input, window, cx);
            self.key_input = Some(input);
        }
        #[cfg(target_os = "linux")]
        if self.passphrase_input.is_none() && self.backend == SecretBackend::PassphraseFile {
            let input = cx.new(|cx| InputState::new(window, cx).masked(true));
            input_behavior::blur_on_enter(&input, window, cx);
            self.passphrase_input = Some(input);
            let confirm = cx.new(|cx| InputState::new(window, cx).masked(true));
            input_behavior::blur_on_enter(&confirm, window, cx);
            self.passphrase_confirm = Some(confirm);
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
        if self.backend == SecretBackend::PassphraseFile {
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

        let key = SecretString::from(key_input.read(cx).value().trim().to_owned());
        let api = self.api.clone();
        // Бэкенд уже эффективный (AppView применяет `effective_backend`).
        let backend = self.backend;

        #[cfg(target_os = "linux")]
        let passphrase = if self.backend == SecretBackend::PassphraseFile {
            self.passphrase_input
                .as_ref()
                .map(|entity| SecretString::from(entity.read(cx).value().to_string()))
        } else {
            None
        };

        cx.spawn(async move |this, cx| {
            if let Some(outcome) =
                OnboardingOutcome::validation_failure(api.validate_key(&key).await)
            {
                this.update(cx, |view, cx| {
                    view.busy = false;
                    view.outcome = Some(outcome);
                    cx.notify();
                })
                .ok();
                return;
            }

            // Сохранение в хранилище (блокирующее — в фоне).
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
                // Вне Linux passphrase_file недоступен (§6.2); AppView
                // передаёт эффективный бэкенд, но match должен быть полным.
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
                        view.key_input = None;
                        #[cfg(target_os = "linux")]
                        {
                            view.passphrase_input = None;
                            view.passphrase_confirm = None;
                        }
                        view.saved_key = Some(key);
                        view.outcome = Some(OnboardingOutcome::KeySaved);
                        cx.notify();
                    })
                    .ok();
                }
                #[cfg(target_os = "linux")]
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

impl Render for OnboardingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.logout_pending() {
            let message = if self.removing_key() {
                "Удаление сохранённого ключа…"
            } else {
                "Не удалось удалить API-ключ. Восстановите доступ к хранилищу и повторите попытку."
            };
            return div()
                .size_full()
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .items_center()
                .justify_center()
                .child(tr(message))
                .when(!self.removing_key(), |el| {
                    el.child(
                        Button::new("retry-logout")
                            .primary()
                            .label(tr("Повторить"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.remove_key(secrets::try_delete_stored_key, cx)
                            })),
                    )
                });
        }
        self.ensure_inputs(window, cx);
        let palette = current_palette(cx);

        let mut view = div()
            .w_full()
            .min_h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p_4()
            .gap_4()
            .child(
                img(ImageSource::from(Arc::clone(&ONBOARDING_LOGO)))
                    .w(rems(7.5))
                    .h(rems(7.5))
                    .object_fit(ObjectFit::Contain),
            )
            .child(div().text_lg().child(tr("nh-rs — Первый запуск")))
            .child(div().text_sm().child(tr("Введите API-ключ для входа")));
        let current_language = crate::ui::i18n::current_language();
        let alternate_language = if current_language == LanguageSetting::Russian {
            LanguageSetting::English
        } else {
            LanguageSetting::Russian
        };
        let alternate_label = if alternate_language == LanguageSetting::Russian {
            "Русский"
        } else {
            "English"
        };
        view = view.child(
            Button::new("onboarding-language")
                .label(format!("{}: {}", tr("Язык"), alternate_label))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.pick_language(alternate_language, cx)),
                ),
        );
        if self.suggest_system_language {
            let system_language = crate::ui::i18n::system_language();
            let label = if system_language == LanguageSetting::Russian {
                "Русский"
            } else {
                "English"
            };
            view = view.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(tr("Язык системы доступен в приложении:"))
                    .child(label)
                    .child(
                        Button::new("onboarding-use-system-language")
                            .label(tr("Переключить"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.pick_language(system_language, cx)
                            })),
                    ),
            );
        }
        // Уведомление (этап 6): «ключ не принят», «вы вышли» и т. п.
        if let Some(notice) = &self.notice {
            view = view.child(
                div()
                    .text_sm()
                    .w(rems(22.5))
                    .max_w_full()
                    .text_color(palette.text_secondary)
                    .child(tr_static(notice)),
            );
        }
        if let Some(entity) = &self.key_input {
            input_behavior::localize_placeholder(entity, "API-ключ", window, cx);
            view = view.child(div().w(rems(20.)).max_w_full().child(
                input_behavior::blur_on_outside(entity.clone(), Input::new(entity), cx),
            ));
        }
        #[cfg(target_os = "linux")]
        {
            if self.backend == SecretBackend::PassphraseFile {
                view = view
                    .child(
                        div()
                            .text_sm()
                            .w(rems(22.5)).max_w_full()
                            .child(tr("Защита файла целиком зависит от стойкости вашего пароля. Восстановить фразу нельзя.")),
                    );
                if let Some(entity) = &self.passphrase_input {
                    let label = tr_format!(
                        "Парольная фраза (мин. {} симв., рекомендуется {}+)",
                        "Passphrase (at least {} characters, {}+ recommended)",
                        secrets::passphrase_file::MIN_PASSPHRASE_LEN,
                        secrets::passphrase_file::RECOMMENDED_PASSPHRASE_LEN
                    );
                    input_behavior::set_placeholder(entity, label, window, cx);
                    view = view.child(div().w(rems(20.)).max_w_full().child(
                        input_behavior::blur_on_outside(entity.clone(), Input::new(entity), cx),
                    ));
                }
                if let Some(entity) = &self.passphrase_confirm {
                    input_behavior::localize_placeholder(
                        entity,
                        "Повторите парольную фразу",
                        window,
                        cx,
                    );
                    view = view.child(div().w(rems(20.)).max_w_full().child(
                        input_behavior::blur_on_outside(entity.clone(), Input::new(entity), cx),
                    ));
                }
                view = view.child(
                    Button::new("onboarding-forgot")
                        .label(tr("Забыл пароль"))
                        .on_click(cx.listener(|this, _, _, cx| this.forgot_password(cx))),
                );
            }
        }

        view.child(
            Button::new("onboarding-check")
                .primary()
                .label(tr_static(if self.busy {
                    "Проверка…"
                } else {
                    "Проверить и сохранить"
                }))
                .disabled(self.busy)
                .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
        )
        .when_some(self.outcome.as_ref(), |el, outcome| {
            let (text, color): (String, Hsla) = match outcome {
                OnboardingOutcome::KeySaved => (tr("Ключ сохранён"), palette.success),
                OnboardingOutcome::InvalidKey => (
                    tr("Сервис не принял ключ. Проверьте ключ и права доступа."),
                    palette.error,
                ),
                OnboardingOutcome::NetworkError => {
                    (tr("Сеть недоступна. Ключ не сохранён."), palette.error)
                }
                OnboardingOutcome::ValidationError(error) => (error.user_message(), palette.error),
                OnboardingOutcome::StorageUnavailable => (
                    tr("Системное хранилище недоступно. Выберите вариант хранения."),
                    palette.error,
                ),
                #[cfg(target_os = "linux")]
                OnboardingOutcome::PassphraseInvalid => {
                    let text = tr_format!(
                        "Парольная фраза слишком короткая (минимум {} символов).",
                        "The passphrase is too short (at least {} characters required).",
                        secrets::passphrase_file::MIN_PASSPHRASE_LEN
                    );
                    (text, palette.error)
                }
                #[cfg(target_os = "linux")]
                OnboardingOutcome::PassphraseMismatch => {
                    (tr("Парольные фразы не совпадают"), palette.error)
                }
                #[cfg(target_os = "linux")]
                OnboardingOutcome::FileDeleted => (
                    tr("Файл ключа удалён. Введите API-ключ заново."),
                    palette.text_secondary,
                ),
            };
            el.child(div().text_sm().text_color(color).child(text))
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
            .w_full()
            .min_h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p_4()
            .gap_4()
            .child(div().text_lg().child(tr("Хранилище недоступно")))
            .child(
                div()
                    .text_sm()
                    .w(rems(22.5)).max_w_full()
                    .child(tr(if cfg!(target_os = "linux") {
                        "Не найдено системное хранилище паролей. Запустите gnome-keyring или KWallet либо выберите другой вариант."
                    } else if cfg!(target_os = "macos") {
                        "Нет доступа к связке ключей macOS. Повторите попытку."
                    } else {
                        "Нет доступа к диспетчеру учётных данных Windows. Повторите попытку."
                    })),
            )
            .child(
                Button::new("storage-retry")
                    .primary()
                    .label(tr("Повторить"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice = Some(SecretBackend::Keyring);
                        cx.notify();
                    })),
            )
            .when(cfg!(target_os = "linux"), |el| {
                el.child(
                    Button::new("storage-passphrase")
                        .label(tr("Зашифрованный файл с паролем"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.choice = Some(SecretBackend::PassphraseFile);
                            cx.notify();
                        })),
                )
            })
            .child(
                Button::new("storage-session")
                    .label(tr("Не сохранять"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choice = Some(SecretBackend::Session);
                        cx.notify();
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::OnboardingOutcome;
    use crate::api::ApiError;

    #[gpui::test]
    fn logout_requires_successful_removal_before_sign_in(cx: &mut gpui::TestAppContext) {
        use super::{OnboardingView, Removal, SecretBackend, SecretsError};
        use gpui::AppContext as _;
        let view = cx.new(|cx| {
            OnboardingView::new(
                cx,
                std::sync::Arc::new(crate::api::mock::MockMangaApi::new()),
                SecretBackend::Keyring,
                None,
            )
        });
        view.update(cx, |view, cx| {
            view.remove_key(|_| Err(SecretsError::StorageUnavailable), cx);
            view.remove_key(|_| panic!("duplicate deletion"), cx);
            assert!(view.removing_key() && view.notice.is_none());
        });
        cx.run_until_parked();
        view.update(cx, |view, cx| {
            assert!(view.removal == Removal::Failed && view.notice.is_none());
            view.remove_key(
                |backend| {
                    assert!(backend == SecretBackend::Keyring);
                    Ok(())
                },
                cx,
            );
        });
        cx.run_until_parked();
        view.update(cx, |view, _| {
            assert!(!view.logout_pending());
            assert_eq!(view.notice, Some("Вы вышли. Введите API-ключ заново."));
        });
    }

    #[test]
    fn validation_reports_http_errors_without_rejecting_key() {
        assert!(matches!(
            OnboardingOutcome::validation_failure(Err(ApiError::Http {
                status: 404,
                message: "private response body".into(),
            })),
            Some(OnboardingOutcome::ValidationError(ApiError::Http {
                status: 404,
                ..
            }))
        ));
        assert!(matches!(
            OnboardingOutcome::validation_failure(Err(ApiError::RateLimited {
                retry_after: Some(30),
            })),
            Some(OnboardingOutcome::ValidationError(ApiError::RateLimited {
                retry_after: Some(30)
            }))
        ));
    }
}
