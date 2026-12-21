//! Экран настроек (§3 `AGENTS.md`, этап 6): тема, смена ключа, выход.
//!
//! Действия фиксируются флагами; AppView наблюдает за сущностью и применяет
//! их (паттерн §6.2: notify → take):
//! - выбор темы → запись в `settings.toml` + [`gpui_component::Theme::change`]
//!   и палитра §9 (применяется без пересоздания экранов — палитра читается
//!   из глобали в `render`);
//! - «Сменить ключ» → пересоздание Onboarding (повтор ввода, §6);
//! - «Выйти» → удаление ключа согласно бэкенду (§6.2) и Onboarding.

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{h_flex, v_flex};

use crate::settings::{SecretBackend, ThemeSetting};
use crate::ui::theme::current_palette;

/// Подпись бэкенда хранения ключа для экрана настроек (§6.2).
fn backend_label(backend: SecretBackend) -> &'static str {
    match backend {
        SecretBackend::Keyring => "системное хранилище (keyring)",
        // Вне Linux passphrase_file недоступен; AppView передаёт
        // эффективный бэкенд, но match должен быть полным.
        #[cfg(target_os = "linux")]
        SecretBackend::PassphraseFile => "зашифрованный файл (api-key.age)",
        #[cfg(not(target_os = "linux"))]
        SecretBackend::PassphraseFile => "не сохраняется (session)",
        SecretBackend::Session => "не сохраняется (session)",
    }
}

/// Экран настроек.
pub struct SettingsView {
    /// Текущая тема (для подсветки активного варианта).
    theme: ThemeSetting,
    /// Бэкенд хранения ключа (информационная строка).
    backend: SecretBackend,
    /// Выбрана тема (AppView забирает через `take_theme_pick`).
    theme_pick: Option<ThemeSetting>,
    /// Запрошена смена ключа (AppView: пересоздать Onboarding).
    change_key: bool,
    /// Запрошен выход (AppView: удалить ключ → Onboarding).
    logout: bool,
    /// Запрошен возврат в Library (AppView).
    back: bool,
}

impl SettingsView {
    /// Создаёт экран настроек для текущей темы и бэкенда.
    pub fn new(theme: ThemeSetting, backend: SecretBackend) -> Self {
        Self {
            theme,
            backend,
            theme_pick: None,
            change_key: false,
            logout: false,
            back: false,
        }
    }

    /// Забирает выбранную тему (AppView: применить и записать в настройки).
    pub fn take_theme_pick(&mut self) -> Option<ThemeSetting> {
        std::mem::take(&mut self.theme_pick)
    }

    /// Забирает запрос смены ключа.
    pub fn take_change_key(&mut self) -> bool {
        std::mem::take(&mut self.change_key)
    }

    /// Забирает запрос выхода.
    pub fn take_logout(&mut self) -> bool {
        std::mem::take(&mut self.logout)
    }

    /// Забирает запрос возврата.
    pub fn take_back(&mut self) -> bool {
        std::mem::take(&mut self.back)
    }

    /// Кнопка выбора темы: активная подсвечивается primary-вариантом.
    fn theme_button(&self, setting: ThemeSetting, cx: &mut Context<Self>) -> Button {
        let id = match setting {
            ThemeSetting::Dark => "settings-theme-dark",
            ThemeSetting::Light => "settings-theme-light",
        };
        let label = match setting {
            ThemeSetting::Dark => "Тёмная",
            ThemeSetting::Light => "Светлая",
        };
        let mut button = Button::new(id).label(label);
        if self.theme == setting {
            button = button.primary();
        }
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.theme = setting;
            this.theme_pick = Some(setting);
            cx.notify();
        }))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);

        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .child(div().text_lg().child("Настройки"))
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(format!("Хранилище ключа: {}", backend_label(self.backend))),
            )
            .child(div().text_sm().child("Тема оформления:"))
            .child(
                h_flex()
                    .gap_2()
                    .child(self.theme_button(ThemeSetting::Dark, cx))
                    .child(self.theme_button(ThemeSetting::Light, cx)),
            )
            .child(
                Button::new("settings-change-key")
                    .label("Сменить ключ")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.change_key = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("settings-logout")
                    .label("Выйти")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.logout = true;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("settings-back")
                    .label("Назад")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.back = true;
                        cx.notify();
                    })),
            )
    }
}
