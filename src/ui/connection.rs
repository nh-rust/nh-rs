//! Редактор прокси, доступный из настроек и с экрана первого запуска.

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{Disableable as _, h_flex, v_flex};
use secrecy::SecretString;

use crate::api::client::NhentaiClient;
use crate::network::{
    self, CheckResult, Connection, ConnectionError, Network, ProxyMode, ProxySettings,
};
use crate::settings::Settings;

use super::i18n::{tr, tr_format, tr_static};
use super::input;
use super::scale::scaled_px;
use super::theme::current_palette;

/// Редактирует черновик и применяет полностью подготовленное подключение.
pub(crate) struct ConnectionView {
    network: Network,
    mode: ProxyMode,
    save_password: bool,
    fields: Option<Fields>,
    notice: Option<Notice>,
    task: Option<Task<()>>,
}

struct Fields {
    host: Entity<InputState>,
    port: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
}

enum Notice {
    Checked(CheckResult),
    Applied,
    NotSaved,
    Checking,
    Applying,
}

fn mode_label(mode: ProxyMode) -> &'static str {
    match mode {
        ProxyMode::System => tr_static("Системный прокси"),
        ProxyMode::Direct => tr_static("Без прокси"),
        ProxyMode::Http => "HTTP",
        ProxyMode::Https => "HTTPS",
        ProxyMode::Socks5 => "SOCKS5 (DNS)",
    }
}

fn error_text(error: ConnectionError) -> &'static str {
    tr_static(match error {
        ConnectionError::Address => "Укажите имя сервера или IP без схемы и порт от 1 до 65535.",
        ConnectionError::Credentials => "Проверьте формат логина и пароля прокси.",
        ConnectionError::PasswordRequired => "Введите пароль прокси.",
        ConnectionError::Storage => {
            "Запись пароля недоступна. Введите пароль и при необходимости отключите его сохранение."
        }
        ConnectionError::Client => "Не удалось создать подключение.",
    })
}

impl Notice {
    fn text(&self) -> String {
        match self {
            Self::Checked(CheckResult::Success) => tr("API доступен с этими настройками."),
            Self::Checked(CheckResult::Configuration(error)) => error_text(*error).into(),
            Self::Checked(CheckResult::ProxyAuth) => tr("Прокси не принял учётные данные."),
            Self::Checked(CheckResult::Http(status)) => {
                tr_format!(
                    "Проверка вернула HTTP {status}.",
                    "The check returned HTTP {status}."
                )
            }
            Self::Checked(CheckResult::Timeout) => tr("Время ожидания соединения истекло."),
            Self::Checked(CheckResult::Unavailable) => tr(
                "Не удалось подключиться. Проверьте адрес, доступность сервера и настройки прокси.",
            ),
            Self::Applied => tr("Подключение применено."),
            Self::NotSaved => tr("Не удалось сохранить настройки."),
            Self::Checking => tr("Проверка соединения…"),
            Self::Applying => tr("Применение подключения…"),
        }
    }
}

impl ConnectionView {
    pub(crate) fn new(network: Network) -> Self {
        let (active, _, _) = network.active();
        Self {
            network,
            mode: active.mode,
            save_password: active.credential.is_some(),
            fields: None,
            notice: None,
            task: None,
        }
    }

    fn init_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fields.is_some() {
            return;
        }
        let (active, _, _) = self.network.active();
        let mut field = |value: String, masked| {
            let field = cx.new(|cx| InputState::new(window, cx).masked(masked));
            field.update(cx, |state, cx| state.set_value(value, window, cx));
            cx.subscribe_in(&field, window, |view, _, event, _, cx| {
                if matches!(event, InputEvent::Change) && view.task.is_none() {
                    view.notice = None;
                    cx.notify();
                }
            })
            .detach();
            field
        };
        let port = if active.port == 0 {
            String::new()
        } else {
            active.port.to_string()
        };
        self.fields = Some(Fields {
            host: field(active.host, false),
            port: field(port, false),
            username: field(active.username, false),
            password: field(String::new(), true),
        });
    }

    fn draft_settings(&self, cx: &App) -> ProxySettings {
        let fields = self.fields.as_ref().expect("proxy fields initialized");
        let mut settings = ProxySettings {
            mode: self.mode,
            ..Default::default()
        };
        if !self.mode.manual() {
            return settings;
        }
        settings.host = fields.host.read(cx).value().trim().to_owned();
        settings.port = fields
            .port
            .read(cx)
            .value()
            .trim()
            .parse()
            .unwrap_or_default();
        settings.username = fields.username.read(cx).value().to_string();
        settings
    }

    fn draft_password(&self, settings: &ProxySettings, cx: &App) -> Option<SecretString> {
        if !settings.mode.manual() {
            return None;
        }
        let fields = self.fields.as_ref().expect("proxy fields initialized");
        let input = fields.password.read(cx).value();
        if !input.is_empty() {
            return Some(SecretString::from(input.to_string()));
        }
        let (active, previous_password, _) = self.network.active();
        same_proxy(settings, &active)
            .then_some(previous_password)
            .flatten()
    }

    fn run(&mut self, apply: bool, window: &Window, cx: &mut Context<Self>) {
        if self.task.is_some() {
            return;
        }
        let settings = self.draft_settings(cx);
        let password = self.draft_password(&settings, cx);
        let save_password = self.save_password;
        self.notice = Some(if apply {
            Notice::Applying
        } else {
            Notice::Checking
        });
        let executor = cx.background_executor().clone();
        self.task = Some(cx.spawn_in(window, async move |this, cx| {
            let work = async move {
                let mut connection = Connection::build(settings, password.clone());
                if !apply {
                    return Err(Notice::Checked(
                        connection.check(&NhentaiClient::base_url()).await,
                    ));
                }
                connection
                    .status()
                    .map_err(|err| Notice::Checked(CheckResult::Configuration(err)))?;
                if save_password && let Some(password) = password.as_ref() {
                    let id = network::save_password(password)
                        .map_err(|err| Notice::Checked(CheckResult::Configuration(err)))?;
                    connection.settings.credential = Some(id);
                }
                Ok(connection)
            };
            let mut result = Some(executor.spawn(async_compat::Compat::new(work)).await);
            let _ = cx.update(|window, cx| {
                this.update(cx, |view, cx| {
                    match result.take().expect("pending connection result") {
                        Err(notice) => view.notice = Some(notice),
                        Ok(connection) => {
                            let mut settings = Settings::load();
                            let old_id = settings.proxy.credential;
                            let new_id = connection.settings.credential;
                            settings.proxy = connection.settings.clone();
                            let obsolete = if settings.save().is_ok() {
                                view.network.replace(connection);
                                view.save_password = new_id.is_some();
                                if let Some(fields) = &view.fields {
                                    fields
                                        .password
                                        .update(cx, |input, cx| input.set_value("", window, cx));
                                }
                                view.notice = Some(Notice::Applied);
                                old_id
                            } else {
                                view.notice = Some(Notice::NotSaved);
                                new_id
                            };
                            if let Some(id) = obsolete {
                                cx.background_executor()
                                    .spawn(async move { network::remove_password(id) })
                                    .detach();
                            }
                        }
                    }
                    view.task = None;
                    cx.notify();
                })
            });
            if let Some(Ok(connection)) = result
                && let Some(id) = connection.settings.credential
            {
                executor
                    .spawn(async move { network::remove_password(id) })
                    .detach();
            }
        }));
        cx.notify();
    }
}

fn same_proxy(left: &ProxySettings, right: &ProxySettings) -> bool {
    left.mode == right.mode
        && left.host == right.host
        && left.port == right.port
        && left.username == right.username
}

impl Render for ConnectionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.init_fields(window, cx);
        let palette = current_palette(cx);
        let (active, existing_password, status) = self.network.active();
        let draft = self.draft_settings(cx);
        let same_proxy = same_proxy(&draft, &active);
        let unchanged = same_proxy
            && (!draft.mode.manual() || self.save_password == active.credential.is_some())
            && (!draft.mode.manual()
                || self
                    .fields
                    .as_ref()
                    .is_some_and(|fields| fields.password.read(cx).value().is_empty()));
        let busy = self.task.is_some();
        let fields = self.fields.as_ref().expect("proxy fields initialized");
        let inputs = [
            (&fields.host, "Сервер", "Имя сервера или IP"),
            (&fields.port, "Порт", "Например, 8080"),
            (&fields.username, "Логин прокси", "Необязательно"),
            (&fields.password, "Пароль прокси", "Необязательно"),
        ];
        let mut panel = v_flex()
            .w_full()
            .items_start()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(tr_format!(
                        "Активный режим: {}",
                        "Active mode: {}",
                        mode_label(active.mode)
                    )),
            )
            .when_some(status.err(), |panel, error| {
                panel.child(
                    div()
                        .text_sm()
                        .text_color(palette.error)
                        .child(error_text(error)),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .children(ProxyMode::ALL.map(|mode| {
                        Button::new(format!("proxy-mode-{mode:?}"))
                            .label(mode_label(mode))
                            .disabled(busy)
                            .when(self.mode == mode, |button| button.primary())
                            .on_click(cx.listener(move |view, _, window, cx| {
                                if view.mode != mode {
                                    view.mode = mode;
                                    if let Some(fields) = &view.fields {
                                        fields.password.update(cx, |input, cx| {
                                            input.set_value("", window, cx)
                                        });
                                    }
                                    view.notice = None;
                                    cx.notify();
                                }
                            }))
                    })),
            );
        if self.mode == ProxyMode::System {
            #[cfg(windows)]
            let hint = "Используются переменные HTTP_PROXY, HTTPS_PROXY, ALL_PROXY, NO_PROXY и ручные настройки прокси Windows. PAC и автообнаружение не поддерживаются.";
            #[cfg(target_os = "macos")]
            let hint = "Используются переменные прокси окружения или системные настройки прокси macOS. PAC и автообнаружение не поддерживаются.";
            #[cfg(not(any(windows, target_os = "macos")))]
            let hint = "Используются переменные прокси окружения или ручной прокси из GSettings. Нажмите «Применить», чтобы перечитать настройки системы.";
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(tr(hint)),
            );
        }
        if self.mode.manual() {
            for (field, label, placeholder) in inputs {
                input::localize_placeholder(field, placeholder, window, cx);
                panel = panel.child(
                    v_flex()
                        .w(scaled_px(420., cx))
                        .max_w_full()
                        .gap_1()
                        .text_sm()
                        .child(tr(label))
                        .child(input::blur_on_outside(
                            field.clone(),
                            Input::new(field).disabled(busy),
                            cx,
                        )),
                );
            }
            if self.mode == ProxyMode::Socks5 {
                panel = panel.child(
                    div()
                        .text_sm()
                        .text_color(palette.text_secondary)
                        .child(tr("Имена сайтов разрешает SOCKS5-прокси.")),
                );
            }
            panel = panel
                .when(
                    existing_password.is_some()
                        && same_proxy
                        && fields.password.read(cx).value().is_empty(),
                    |panel| {
                        panel.child(div().text_sm().text_color(palette.text_secondary).child(tr(
                            "Используется текущий пароль. Чтобы заменить его, введите новый.",
                        )))
                    },
                )
                .child(
                    Checkbox::new("proxy-save-password")
                        .label(tr("Сохранить пароль в системном хранилище"))
                        .checked(self.save_password && !draft.username.is_empty())
                        .disabled(busy || draft.username.is_empty())
                        .on_click(cx.listener(|view, checked: &bool, _, cx| {
                            view.save_password = *checked;
                            view.notice = None;
                            cx.notify();
                        })),
                )
                .child(div().text_sm().text_color(palette.text_secondary).child(tr(
                    "Без сохранения пароль действует до закрытия приложения.",
                )));
        }
        panel
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("proxy-test")
                            .label(tr("Проверить соединение"))
                            .disabled(busy)
                            .on_click(
                                cx.listener(|view, _, window, cx| view.run(false, window, cx)),
                            ),
                    )
                    .child(
                        Button::new("proxy-apply")
                            .primary()
                            .label(tr("Применить"))
                            .disabled(
                                busy || (unchanged
                                    && status.is_ok()
                                    && self.mode != ProxyMode::System),
                            )
                            .on_click(
                                cx.listener(|view, _, window, cx| view.run(true, window, cx)),
                            ),
                    ),
            )
            .when(!unchanged && !busy, |panel| {
                panel.child(
                    div()
                        .text_sm()
                        .text_color(palette.text_secondary)
                        .child(tr("Есть неприменённые изменения.")),
                )
            })
            .when_some(self.notice.as_ref(), |panel, notice| {
                let color = match notice {
                    Notice::Applied | Notice::Checked(CheckResult::Success) => palette.success,
                    Notice::Checking | Notice::Applying => palette.text_secondary,
                    _ => palette.error,
                };
                panel.child(div().text_sm().text_color(color).child(notice.text()))
            })
    }
}
