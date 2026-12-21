//! Экран настроек (§3 `AGENTS.md`, этапы 6–7b): тема, фильтры, смена ключа, выход.
//!
//! Действия фиксируются флагами; AppView наблюдает за сущностью и применяет
//! их (паттерн §6.2: notify → take):
//! - выбор темы → запись в `settings.toml` + [`gpui_component::Theme::change`]
//!   и палитра §9 (применяется без пересоздания экранов — палитра читается
//!   из глобали в `render`);
//! - сохранение фильтров (этап 7b) → запись [`Filters`]
//!   в `settings.toml` + флаг [`SettingsView::take_filters_saved`]:
//!   AppView перечитывает пресет и обновляет каталог;
//! - «Сменить ключ» → пересоздание Onboarding (повтор ввода, §6);
//! - «Выйти» → удаление ключа согласно бэкенду (§6.2) и Onboarding.

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{h_flex, v_flex};

use crate::settings::{Filters, SecretBackend, Settings, ThemeSetting};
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
    /// Сохранены фильтры (этап 7b; AppView забирает через
    /// `take_filters_saved` и обновляет каталог).
    filters_saved: bool,
    /// Уведомление раздела фильтров (например, ошибка записи).
    filters_notice: Option<String>,
    /// Поля фильтров (создаются лениво в `render`: нужен `&mut Window`).
    language_input: Option<Entity<InputState>>,
    exclude_input: Option<Entity<InputState>>,
    sort_input: Option<Entity<InputState>>,
}

impl SettingsView {
    /// Создаёт экран настроек для текущей темы и бэкенда. Поля фильтров
    /// предзаполняются текущим пресетом при первом render
    /// ([`ensure_filter_inputs`](Self::ensure_filter_inputs) читает
    /// `settings.toml`).
    pub fn new(theme: ThemeSetting, backend: SecretBackend) -> Self {
        Self {
            theme,
            backend,
            theme_pick: None,
            change_key: false,
            logout: false,
            back: false,
            filters_saved: false,
            filters_notice: None,
            language_input: None,
            exclude_input: None,
            sort_input: None,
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

    /// Забирает факт сохранения фильтров (AppView, этап 7b): перечитать
    /// пресет из `settings.toml` и обновить каталог.
    pub fn take_filters_saved(&mut self) -> bool {
        std::mem::take(&mut self.filters_saved)
    }

    /// Создаёт поля фильтров при первом render (нужен `&mut Window`);
    /// предзаполняет текущим пресетом.
    fn ensure_filter_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.language_input.is_some() {
            return;
        }
        let filters = Settings::load().filters;
        self.language_input =
            Some(cx.new(|cx| InputState::new(window, cx).placeholder("Язык, например english")));
        self.exclude_input = Some(cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Исключённые теги через запятую, например tag-1, group-2")
        }));
        self.sort_input = Some(cx.new(|cx| {
            InputState::new(window, cx).placeholder("Сортировка, например popular или date")
        }));
        if let Some(input) = &self.language_input {
            let value = filters.language.unwrap_or_default();
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        if let Some(input) = &self.exclude_input {
            let value = filters.exclude_tags.join(", ");
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        if let Some(input) = &self.sort_input {
            let value = filters.sort.unwrap_or_default();
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
    }

    /// Читает поля фильтров и сохраняет пресет в `settings.toml` (этап 7b).
    /// Успех фиксируется флагом [`take_filters_saved`](Self::take_filters_saved);
    /// ошибка записи показывается уведомлением (пресет в файл не попал).
    fn save_filters(&mut self, cx: &mut Context<Self>) {
        let read = |entity: &Option<Entity<InputState>>| {
            entity
                .as_ref()
                .map(|input| input.read(cx).value().to_string())
                .unwrap_or_default()
        };
        let trimmed = |value: String| -> Option<String> {
            let value = value.trim().to_string();
            if value.is_empty() { None } else { Some(value) }
        };
        let filters = Filters {
            language: trimmed(read(&self.language_input)),
            exclude_tags: read(&self.exclude_input)
                .split(',')
                .map(str::trim)
                .filter(|slug| !slug.is_empty())
                .map(str::to_string)
                .collect(),
            sort: trimmed(read(&self.sort_input)),
        };
        let mut settings = Settings::load();
        settings.filters = filters;
        match settings.save() {
            Ok(()) => {
                self.filters_saved = true;
                self.filters_notice = None;
            }
            Err(err) => {
                tracing::warn!(
                    %err,
                    "не удалось записать settings.toml — фильтры не сохранятся после перезапуска"
                );
                self.filters_notice = Some(
                    "Не удалось записать settings.toml — фильтры не сохранятся после перезапуска."
                        .into(),
                );
            }
        }
        cx.notify();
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_filter_inputs(window, cx);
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
            // Фильтры (этап 7b): пресет в settings.toml, «на все действия».
            .child(div().text_sm().child("Фильтры каталога:"))
            .child(div().text_sm().text_color(palette.text_secondary).child(
                "Язык и исключённые теги применяются ко всем спискам; сортировка — \
                         к поиску и спискам по тегу.",
            ))
            .child(
                div().w(px(420.)).child(Input::new(
                    self.language_input
                        .as_ref()
                        .expect("поля фильтров созданы в ensure_filter_inputs"),
                )),
            )
            .child(
                div().w(px(420.)).child(Input::new(
                    self.exclude_input
                        .as_ref()
                        .expect("поля фильтров созданы в ensure_filter_inputs"),
                )),
            )
            .child(
                div().w(px(420.)).child(Input::new(
                    self.sort_input
                        .as_ref()
                        .expect("поля фильтров созданы в ensure_filter_inputs"),
                )),
            )
            .child(
                Button::new("settings-save-filters")
                    .label("Сохранить фильтры")
                    .on_click(cx.listener(|this, _, _, cx| this.save_filters(cx))),
            )
            .when_some(self.filters_notice.clone(), |el, notice| {
                el.child(div().text_sm().text_color(palette.error).child(notice))
            })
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
