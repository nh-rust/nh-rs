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

mod about;
pub(crate) use about::update_message;
#[cfg(feature = "local-web")]
mod local_access;
#[cfg(feature = "local-web")]
pub(crate) use local_access::{LocalAccess, TrayInvitation};

use crate::ui::i18n::{TRANSLATION_PERCENT, tr, tr_format, tr_static};
use crate::ui::scale::{self, scaled_px};

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{h_flex, v_flex};

use crate::offline::Downloads;
use crate::settings::{
    Filters, LanguageSetting, PageFilter, PageOp, ReaderMode, SaveError, SecretBackend, Settings,
    ThemeSetting, UiScale,
};
use crate::ui::input as input_behavior;
use crate::ui::theme::{Palette, current_palette};
use gpui_component::Disableable as _;
use gpui_component::checkbox::Checkbox;
use std::path::PathBuf;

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

/// Результат записи настроек на диск, отдельный от применения в интерфейсе.
#[derive(Clone, Copy)]
pub(crate) enum SaveNotice {
    Saved,
    Failed,
}

impl SaveNotice {
    pub(crate) fn from_result(result: Result<(), SaveError>) -> Self {
        match result {
            Ok(()) => Self::Saved,
            Err(err) => {
                tracing::warn!(%err, "не удалось сохранить настройки");
                Self::Failed
            }
        }
    }

    pub(crate) fn render(self, cx: &App) -> Div {
        let palette = current_palette(cx);
        let color = match self {
            Self::Saved => palette.success,
            Self::Failed => palette.error,
        };
        self.render_with_color(color)
    }

    /// Render the message with an explicit foreground, for the reader's AMOLED palette.
    pub(crate) fn render_with_color(self, color: Hsla) -> Div {
        let text = match self {
            Self::Saved => "✓ Настройки сохранены",
            Self::Failed => "Не удалось сохранить настройки.",
        };
        div().text_sm().text_color(color).child(tr_static(text))
    }
}

/// Экран настроек.
pub struct SettingsView {
    section: Section,
    scroll: ScrollHandle,
    downloads: Entity<Downloads>,
    connection: Entity<super::connection::ConnectionView>,
    #[cfg(feature = "local-web")]
    local_access: Option<Entity<LocalAccess>>,
    api: crate::api::ApiHandle,
    network: crate::network::Network,
    /// Текущая тема (для подсветки активного варианта).
    theme: ThemeSetting,
    scale_notice: Option<SaveNotice>,
    /// Бэкенд хранения ключа (информационная строка).
    backend: SecretBackend,
    /// Выбрана тема (AppView забирает через `take_theme_pick`).
    theme_pick: Option<ThemeSetting>,
    language: LanguageSetting,
    language_pick: Option<LanguageSetting>,
    language_notice: Option<SaveNotice>,
    /// Запрошена смена ключа (AppView: пересоздать Onboarding).
    change_key: bool,
    /// Запрошен выход (AppView: удалить ключ → Onboarding).
    logout: bool,
    /// Запрошен возврат в Library (AppView).
    back: bool,
    /// Сохранены фильтры (этап 7b; AppView забирает через
    /// `take_filters_saved` и обновляет каталог).
    filters_saved: bool,
    /// Изменено предпочтение анимации (AppView сразу применяет его).
    animations_changed: Option<bool>,
    /// Уведомление раздела фильтров (например, ошибка записи).
    filters_notice: Option<SaveNotice>,
    filters_dirty: bool,
    reader_notice: Option<SaveNotice>,
    theme_notice: Option<SaveNotice>,
    animations_notice: Option<SaveNotice>,
    /// Поля фильтров (создаются лениво в `render`: нужен `&mut Window`).
    language_input: Option<Entity<InputState>>,
    exclude_input: Option<Entity<InputState>>,
    sort_input: Option<Entity<InputState>>,
    pages_input: Option<Entity<InputState>>,
    op: PageOp,
    pages_invalid: bool,
    export_folder: Option<PathBuf>,
    skip_prompt: bool,
    export_notice: Option<SaveNotice>,
    folder_error: bool,
    changelog_open: bool,
    checking: Option<Task<()>>,
    update: Option<crate::updates::Update>,
    installing: Option<Task<()>>,
    install_result: Option<anyhow::Result<()>>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Section {
    #[default]
    Interface,
    Reading,
    Storage,
    Connection,
    LocalAccess,
    Account,
    About,
}

impl Section {
    const ALL: &'static [Self] = &[
        Self::Interface,
        Self::Reading,
        Self::Storage,
        Self::Connection,
        Self::LocalAccess,
        Self::Account,
        Self::About,
    ];

    fn label(self) -> &'static str {
        tr_static(match self {
            Self::Interface => "Интерфейс",
            Self::Reading => "Чтение и каталог",
            Self::Storage => "Загрузки и хранилище",
            Self::Connection => "Подключение",
            Self::LocalAccess => "Локальный доступ",
            Self::Account => "Аккаунт",
            Self::About => "О приложении",
        })
    }
}

impl SettingsView {
    pub(crate) fn show_storage(&mut self, cx: &mut Context<Self>) {
        self.show_section(Section::Storage, cx);
    }

    #[cfg(feature = "local-web")]
    pub(crate) fn show_local_access(&mut self, cx: &mut Context<Self>) {
        self.show_section(Section::LocalAccess, cx);
    }

    fn show_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Создаёт экран настроек для текущей темы и бэкенда. Поля фильтров
    /// предзаполняются текущим пресетом при первом render
    /// ([`ensure_filter_inputs`](Self::ensure_filter_inputs) читает
    /// `settings.toml`).
    pub fn new(
        api: crate::api::ApiHandle,
        theme: ThemeSetting,
        backend: SecretBackend,
        downloads: Entity<Downloads>,
        connection: Entity<super::connection::ConnectionView>,
        network: crate::network::Network,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&downloads, |_, _, cx| cx.notify()).detach();
        if let Some(desktop) = crate::desktop::Desktop::get(cx) {
            cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        }
        let settings = Settings::load();
        Self {
            section: Section::default(),
            scroll: ScrollHandle::new(),
            downloads,
            connection,
            #[cfg(feature = "local-web")]
            local_access: None,
            api,
            network,
            theme,
            language: settings.language,
            language_pick: None,
            language_notice: None,
            scale_notice: None,
            backend,
            theme_pick: None,
            change_key: false,
            logout: false,
            back: false,
            filters_saved: false,
            animations_changed: None,
            filters_notice: None,
            filters_dirty: false,
            reader_notice: None,
            theme_notice: None,
            animations_notice: None,
            language_input: None,
            exclude_input: None,
            sort_input: None,
            pages_input: None,
            op: PageOp::default(),
            pages_invalid: false,
            export_folder: settings.export_folder(),
            skip_prompt: settings.export_skip_prompt,
            export_notice: None,
            folder_error: false,
            changelog_open: false,
            checking: None,
            update: None,
            installing: None,
            install_result: None,
        }
    }

    /// Use the listener owned by the application rather than by this screen.
    #[cfg(feature = "local-web")]
    pub(crate) fn attach_local_access(&mut self, listener: Entity<LocalAccess>) {
        self.local_access = Some(listener);
    }

    /// Update the selected appearance after a web change.
    #[cfg(feature = "local-web")]
    pub(crate) fn sync_appearance(&mut self, settings: &Settings, cx: &mut Context<Self>) {
        self.theme = settings.theme;
        self.language = settings.language;
        self.language_notice = None;
        self.theme_notice = None;
        cx.notify();
    }

    /// Забирает выбранную тему (AppView: применить и записать в настройки).
    pub fn take_theme_pick(&mut self) -> Option<ThemeSetting> {
        std::mem::take(&mut self.theme_pick)
    }

    pub(crate) fn show_theme_save_result(&mut self, notice: SaveNotice, cx: &mut Context<Self>) {
        self.theme_notice = Some(notice);
        cx.notify();
    }

    pub(crate) fn take_language_pick(&mut self) -> Option<LanguageSetting> {
        self.language_pick.take()
    }

    pub(crate) fn show_language_save_result(&mut self, notice: SaveNotice, cx: &mut Context<Self>) {
        self.language_notice = Some(notice);
        cx.notify();
    }

    fn language_button(&self, language: LanguageSetting, cx: &mut Context<Self>) -> Button {
        let label = match language {
            LanguageSetting::System => tr_static("Системный"),
            LanguageSetting::Russian => "Русский",
            LanguageSetting::English => "English",
        };
        let mut button = Button::new(format!("settings-language-{language:?}")).label(label);
        if self.language == language {
            button = button.primary();
        }
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.language = language;
            this.language_pick = Some(language);
            cx.notify();
        }))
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

    /// Забирает новое предпочтение анимации для применения в корневом окне.
    pub fn take_animations_changed(&mut self) -> Option<bool> {
        self.animations_changed.take()
    }

    /// Создаёт поля фильтров при первом render (нужен `&mut Window`);
    /// предзаполняет текущим пресетом.
    fn ensure_filter_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.language_input.is_some() {
            return;
        }
        let filters = Settings::load().filters;
        self.language_input = Some(cx.new(|cx| InputState::new(window, cx)));
        self.exclude_input = Some(cx.new(|cx| InputState::new(window, cx)));
        self.sort_input = Some(cx.new(|cx| InputState::new(window, cx)));
        let pages = cx.new(|cx| InputState::new(window, cx));
        if let Some(filter) = filters.pages {
            self.op = filter.op;
            pages.update(cx, |state, cx| {
                state.set_value(filter.count.to_string(), window, cx)
            });
        }
        self.pages_input = Some(pages);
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
        for input in [
            &self.language_input,
            &self.exclude_input,
            &self.sort_input,
            &self.pages_input,
        ]
        .into_iter()
        .flatten()
        {
            cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.filters_notice = None;
                    this.filters_dirty = true;
                    this.pages_invalid = false;
                    cx.notify();
                }
                if matches!(event, InputEvent::PressEnter { .. }) {
                    window.blur(cx);
                }
            })
            .detach();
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
        let pages = match trimmed(read(&self.pages_input)) {
            None => None,
            Some(value) => match value.parse::<u32>() {
                Ok(count) => Some(PageFilter { op: self.op, count }),
                Err(_) => {
                    self.pages_invalid = true;
                    self.filters_notice = None;
                    cx.notify();
                    return;
                }
            },
        };
        let filters = Filters {
            pages,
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
        let notice = SaveNotice::from_result(settings.save());
        self.filters_saved = matches!(notice, SaveNotice::Saved);
        if self.filters_saved {
            self.filters_dirty = false;
        }
        self.filters_notice = Some(notice);
        cx.notify();
    }

    /// Кнопка выбора темы: активная подсвечивается primary-вариантом.
    fn save_export(&mut self, folder: Option<PathBuf>, skip: bool, cx: &mut Context<Self>) {
        let mut settings = Settings::load();
        settings.export_dir = folder.clone();
        settings.export_skip_prompt = skip;
        self.folder_error = false;
        let notice = SaveNotice::from_result(settings.save());
        if matches!(notice, SaveNotice::Saved) {
            self.export_folder = folder;
            self.skip_prompt = skip;
        }
        self.export_notice = Some(notice);
        cx.notify();
    }

    fn theme_button(&self, setting: ThemeSetting, cx: &mut Context<Self>) -> Button {
        let id = match setting {
            ThemeSetting::Dark => "settings-theme-dark",
            ThemeSetting::Light => "settings-theme-light",
            ThemeSetting::Amoled => "settings-theme-amoled",
            ThemeSetting::Sepia => "settings-theme-sepia",
            ThemeSetting::Midnight => "settings-theme-midnight",
            ThemeSetting::Sakura => "settings-theme-sakura",
            ThemeSetting::Matcha => "settings-theme-matcha",
        };
        let label = match setting {
            ThemeSetting::Dark => "Тёмная",
            ThemeSetting::Light => "Светлая",
            ThemeSetting::Amoled => "AMOLED",
            ThemeSetting::Sepia => "Сепия",
            ThemeSetting::Midnight => "Полночь",
            ThemeSetting::Sakura => "Сакура",
            ThemeSetting::Matcha => "Матча",
        };
        let palette = Palette::selected(setting);
        let label = tr_static(label);
        let preview = div()
            .size(scaled_px(18., cx))
            .flex_shrink_0()
            .rounded_full()
            .border_1()
            .border_color(palette.border)
            .bg(linear_gradient(
                90.,
                linear_color_stop(palette.accent, 0.499),
                linear_color_stop(palette.background, 0.501),
            ));
        let mut button = Button::new(id)
            .accessibility_label(label)
            .child(h_flex().items_center().gap_2().child(preview).child(label));
        if self.theme == setting {
            button = button.primary();
        }
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.theme = setting;
            this.theme_pick = Some(setting);
            cx.notify();
        }))
    }

    fn scale_button(&self, scale: UiScale, cx: &mut Context<Self>) -> Button {
        let label = format!("{}%", scale.percent());
        let mut button = Button::new(format!("settings-scale-{}", scale.percent())).label(label);
        if scale::current(cx) == scale {
            button = button.primary();
        }
        button.on_click(cx.listener(move |this, _, _, cx| {
            let mut settings = Settings::load();
            settings.ui_scale = scale;
            let notice = SaveNotice::from_result(settings.save());
            // Apply the visual change independently of persistence. A settings
            // write failure should not make the scale control appear inert.
            scale::apply(scale, cx);
            this.scale_notice = Some(notice);
            cx.notify();
        }))
    }
    fn interface_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = current_palette(cx);
        section_panel(self.section.label(), cx)
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(tr("Изменения в этом разделе применяются сразу.")),
            )
            .child(div().text_sm().mt_2().child(tr("Язык интерфейса:")))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(self.language_button(LanguageSetting::System, cx))
                    .child(self.language_button(LanguageSetting::Russian, cx))
                    .child(self.language_button(LanguageSetting::English, cx)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(palette.text_secondary)
                    .child(tr_format!(
                        "Английский перевод: {TRANSLATION_PERCENT}%",
                        "English translation: {TRANSLATION_PERCENT}%"
                    )),
            )
            .when_some(self.language_notice, |el, notice| {
                el.child(notice.render(cx))
            })
            .child(div().text_sm().child(tr("Тема оформления:")))
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .flex_wrap()
                    .child(self.theme_button(ThemeSetting::Dark, cx))
                    .child(self.theme_button(ThemeSetting::Light, cx))
                    .child(self.theme_button(ThemeSetting::Amoled, cx))
                    .child(self.theme_button(ThemeSetting::Sepia, cx))
                    .child(self.theme_button(ThemeSetting::Midnight, cx))
                    .child(self.theme_button(ThemeSetting::Sakura, cx))
                    .child(self.theme_button(ThemeSetting::Matcha, cx)),
            )
            .when_some(self.theme_notice, |el, notice| el.child(notice.render(cx)))
            .child(div().text_sm().mt_2().child(tr("Масштаб интерфейса:")))
            .child(
                h_flex().w_full().gap_2().flex_wrap().children(
                    UiScale::ALL
                        .into_iter()
                        .map(|scale| self.scale_button(scale, cx)),
                ),
            )
            .when_some(self.scale_notice, |el, notice| el.child(notice.render(cx)))
            .child(div().text_sm().mt_2().child(tr("Анимации интерфейса:")))
            .child(
                Checkbox::new("settings-animations")
                    .label(tr("Плавные переходы между экранами и в боковой панели"))
                    .checked(!cx.reduce_motion())
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.animations_changed = Some(*checked);
                        let notice =
                            SaveNotice::from_result(Settings::save_animations_enabled(*checked));
                        this.animations_notice = Some(notice);
                        cx.notify();
                    })),
            )
            .when_some(self.animations_notice, |el, notice| {
                el.child(notice.render(cx))
            })
            // macOS-бета (M1): трея/автозапуска на macOS нет — секция скрыта.
            .when(!cfg!(target_os = "macos"), |el| {
                el.when_some(crate::desktop::Desktop::get(cx), |el, desktop| {
                    let integration = desktop.read(cx);
                    let prefs = integration.preferences();
                    let busy = integration.busy();
                    let available = integration.tray_available();
                    let options = [
                        (
                            "settings-tray",
                            "Показывать иконку в трее",
                            prefs.enabled,
                            busy,
                        ),
                        (
                            "settings-close-to-tray",
                            "Сворачивать в трей при закрытии",
                            prefs.close_to_tray,
                            busy || !available,
                        ),
                        (
                            "settings-autostart",
                            "Запускать при входе в систему",
                            prefs.autostart,
                            busy || !available,
                        ),
                    ];
                    el.child(div().text_sm().mt_2().child(tr("Системный трей")))
                        .children(options.into_iter().map(|(id, label, checked, disabled)| {
                            let desktop = desktop.clone();
                            Checkbox::new(id)
                                .label(tr_static(label))
                                .checked(checked)
                                .disabled(disabled)
                                .on_click(move |checked, _, cx| {
                                    desktop.update(cx, |view, cx| {
                                        let mut prefs = view.preferences();
                                        match id {
                                            "settings-tray" => prefs.enabled = *checked,
                                            "settings-close-to-tray" => {
                                                prefs.close_to_tray = *checked
                                            }
                                            _ => prefs.autostart = *checked,
                                        }
                                        view.apply_preferences(prefs, cx);
                                    });
                                })
                        }))
                        .when_some(
                            integration.settings_error().or_else(|| {
                                (prefs.enabled && !busy && !available)
                                    .then_some("Системный трей недоступен в текущем окружении.")
                            }),
                            |el, error| {
                                el.child(
                                    div()
                                        .text_sm()
                                        .text_color(palette.error)
                                        .child(tr_static(error)),
                                )
                            },
                        )
                })
            })
    }

    fn reading_section(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.ensure_filter_inputs(window, cx);
        let palette = current_palette(cx);
        let settings = Settings::load();
        let filter_width = scaled_px(420., cx);
        section_panel(self.section.label(), cx)
            .child(div().text_sm().text_color(palette.text_secondary).child(tr("Параметры чтения применяются при следующем открытии читалки.")))
            .child(h_flex().gap_2().flex_wrap().children([
                (ReaderMode::Continuous, "Вертикальная прокрутка"), (ReaderMode::Page, "Постранично"),
            ].map(|(mode, label)| {
                Button::new(format!("settings-reader-{mode:?}")).label(tr(label))
                    .when(settings.reader_mode == mode, |button| button.primary())
                    .on_click(cx.listener(move |view, _, _, cx| view.save_reader(cx, |settings| settings.reader_mode = mode)))
            })))
            .child(Checkbox::new("settings-reader-rtl").label(tr("Справа налево в постраничном режиме"))
                .checked(settings.reader_rtl)
                .on_click(cx.listener(|view, checked: &bool, _, cx| view.save_reader(cx, |settings| settings.reader_rtl = *checked))))
            .child(Checkbox::new("settings-page-tint").label(tr("Оттенок страницы в читалке"))
                .checked(settings.page_tint_enabled)
                .on_click(cx.listener(|view, checked: &bool, _, cx| view.save_reader(cx, |settings| settings.page_tint_enabled = *checked))))
            .when_some(self.reader_notice, |el, notice| el.child(notice.render(cx)))
            .child(div().text_sm().child(tr("Фильтры каталога:")))
            .child(div().text_sm().text_color(palette.text_secondary).child(
                tr("Язык, исключения и число страниц действуют в каталоге, поиске и разделе «Популярно сейчас». Сортировка действует в поиске и списках по тегу."),
            ))
            .child(
                div()
                    .w(filter_width)
                    .max_w_full()
                    .child(input_behavior::blur_on_outside(
                        self.language_input
                            .as_ref()
                            .expect("поля фильтров созданы в ensure_filter_inputs")
                            .clone(),
                        Input::new(
                            self.language_input
                                .as_ref()
                                    .expect("поля фильтров созданы в ensure_filter_inputs"),
                        ),
                        cx,
                    )),
            )
            .child(
                div()
                    .w(filter_width)
                    .max_w_full()
                    .child(input_behavior::blur_on_outside(
                        self.exclude_input
                            .as_ref()
                            .expect("поля фильтров созданы в ensure_filter_inputs")
                            .clone(),
                        Input::new(
                            self.exclude_input
                                .as_ref()
                                .expect("поля фильтров созданы в ensure_filter_inputs"),
                        ),
                        cx,
                    )),
            )
            .child(
                div()
                    .w(filter_width)
                    .max_w_full()
                    .child(input_behavior::blur_on_outside(
                        self.sort_input
                            .as_ref()
                            .expect("поля фильтров созданы в ensure_filter_inputs")
                            .clone(),
                        Input::new(
                            self.sort_input
                                .as_ref()
                                .expect("поля фильтров созданы в ensure_filter_inputs"),
                        ),
                        cx,
                    )),
            )
            .child(
                div()
                    .text_sm()
                    .child(tr("Количество страниц · очистите поле, чтобы снять ограничение")),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_1()
                    .flex_wrap()
                    .children(PageOp::ALL.into_iter().map(|op| {
                        Button::new(op.symbol())
                            .label(op.symbol())
                            .when(self.op == op, |b| b.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                 this.op = op;
                                 this.filters_notice = None;
                                 this.filters_dirty = true;
                                cx.notify();
                            }))
                    }))
                    .child(
                        div().w(scaled_px(146., cx)).max_w_full().child(
                            input_behavior::blur_on_outside(
                                self.pages_input
                                    .as_ref()
                                    .expect("pages initialized")
                                    .clone(),
                                Input::new(self.pages_input.as_ref().expect("pages initialized"))
                                    .cleanable(true),
                                cx,
                            ),
                        ),
                    ),
            )
            .when(self.pages_invalid, |el| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(palette.error)
                        .child(tr("Введите целое неотрицательное число страниц.")),
                )
            })
            .child(
                Button::new("settings-save-filters")
                    .label(tr("Сохранить фильтры"))
                    .disabled(!self.filters_dirty)
                    .on_click(cx.listener(|this, _, _, cx| this.save_filters(cx))),
            )
            .when(self.filters_dirty, |el| el.child(div().text_sm().text_color(palette.text_secondary).child(tr("Есть неприменённые изменения."))))
            .when_some(self.filters_notice, |el, notice| {
                el.child(notice.render(cx))
            })
    }

    fn save_reader(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        let mut settings = Settings::load();
        change(&mut settings);
        self.reader_notice = Some(SaveNotice::from_result(settings.save()));
        cx.notify();
    }

    fn storage_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = current_palette(cx);
        let storage = self.downloads.read(cx);
        let busy = storage.storage_busy();
        let empty = storage.entries.is_empty();
        let notice = storage.cleanup_notice;
        let clearing = storage.clearing;
        let count = storage.entries.len();
        let size = storage
            .entries
            .iter()
            .try_fold(0_u64, |sum, entry| entry.bytes.map(|bytes| sum + bytes));
        section_panel(self.section.label(), cx)
            .child(div().text_lg().child(tr("Экспорт CBZ")))
            .child(
                div().text_sm().w_full().child(
                    self.export_folder
                        .as_ref()
                        .map_or_else(|| tr("Папка не выбрана"), |path| path.display().to_string()),
                ),
            )
            .child(
                Button::new("settings-folder")
                    .label(tr("Выбрать папку…"))
                    .on_click(cx.listener(|_, _, _, cx| {
                        choose_folder(cx, |this, folder, cx| match folder {
                            Some(path) => this.save_export(Some(path), this.skip_prompt, cx),
                            None => {
                                this.export_notice = None;
                                this.folder_error = true;
                                cx.notify();
                            }
                        });
                    })),
            )
            .child(
                Checkbox::new("settings-skip-prompt")
                    .label(tr("Больше не спрашивать, куда сохранять"))
                    .checked(self.skip_prompt)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.save_export(this.export_folder.clone(), *checked, cx)
                    })),
            )
            .when_some(self.export_notice, |el, notice| el.child(notice.render(cx)))
            .when(self.folder_error, |el| {
                el.child(
                    div()
                        .text_color(palette.error)
                        .child(tr("Не удалось открыть выбор папки.")),
                )
            })
            .child(div().text_lg().mt_2().child(tr("Хранилище")))
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(if storage.loading {
                        tr("Загрузка…")
                    } else if let Some(bytes) = size {
                        let mib = bytes as f64 / 1_048_576.;
                        tr_format!(
                            "Оффлайн-копий: {count} · {mib:.1} МиБ",
                            "Offline copies: {count} · {mib:.1} MiB"
                        )
                    } else {
                        tr_format!(
                            "Оффлайн-копий: {count} · размер недоступен",
                            "Offline copies: {count} · size unavailable"
                        )
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("settings-clear-cache")
                            .label(tr("Очистить кэш"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                Downloads::confirm_clear(&this.downloads, false, window, cx)
                            })),
                    )
                    .child(
                        Button::new("settings-clear-offline")
                            .label(tr("Очистить оффлайн"))
                            .disabled(busy || empty)
                            .on_click(cx.listener(|this, _, window, cx| {
                                Downloads::confirm_clear(&this.downloads, true, window, cx)
                            })),
                    ),
            )
            .when(busy, |e| {
                e.child(
                    div()
                        .text_sm()
                        .text_color(palette.text_secondary)
                        .child(if clearing {
                            tr("Очистка…")
                        } else {
                            tr("Очистка доступна после завершения операций с файлами.")
                        }),
                )
            })
            .when_some(notice.filter(|_| !busy), |e, result| {
                let (msg, color) = match result {
                    Ok(msg) => (msg, palette.success),
                    Err(msg) => (msg, palette.error),
                };
                e.child(div().text_sm().text_color(color).child(tr_static(msg)))
            })
    }

    fn account_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = current_palette(cx);
        section_panel(self.section.label(), cx)
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(tr("Лимиты API")),
            )
            .child(div().text_sm().child(tr_format!(
                "Клиент: {} запросов за {} с",
                "Client: {} requests per {} s",
                crate::api::client::DEFAULT_RATE_CAPACITY,
                crate::api::client::DEFAULT_RATE_PERIOD_SECS
            )))
            .when_some(self.api.requests_at_last_429(), |el, count| {
                el.child(div().text_sm().child(tr_format!(
                    "При последнем ответе 429 за минуту отправлено запросов: {count}",
                    "Requests sent in the minute ending with the last 429: {count}"
                )))
            })
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_secondary)
                    .child(format!(
                        "{} {}",
                        tr("Хранилище ключа:"),
                        tr(backend_label(self.backend))
                    )),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("settings-change-key")
                            .label(tr("Сменить ключ"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.change_key = true;
                                cx.notify();
                            })),
                    )
                    .child(Button::new("settings-logout").label(tr("Выйти")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.logout = true;
                            cx.notify();
                        }),
                    )),
            )
    }
}

fn section_panel(title: &'static str, cx: &App) -> Div {
    let palette = current_palette(cx);
    v_flex()
        .w_full()
        .max_w(rems(48.))
        .items_start()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(palette.surface)
        .border_1()
        .border_color(palette.border)
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.section == Section::Reading {
            self.ensure_filter_inputs(window, cx);
            for (input, key) in [
                (&self.language_input, "Язык, например english"),
                (
                    &self.exclude_input,
                    "Исключённые теги через запятую, например tag-1, group-2",
                ),
                (&self.sort_input, "Сортировка, например popular или date"),
                (&self.pages_input, "Любое число"),
            ] {
                if let Some(input) = input {
                    input_behavior::localize_placeholder(input, key, window, cx);
                }
            }
        }
        let wide = super::shelf::content_width(window, cx) >= scaled_px(760., cx);
        let menu = div()
            .flex()
            .gap_2()
            .flex_shrink_0()
            .p_4()
            .when(wide, |nav| nav.flex_col().w(rems(13.5)))
            .when(!wide, |nav| nav.flex_wrap())
            .children(Section::ALL.iter().copied().map(|section| {
                let button = Button::new(section.label())
                    .label(section.label())
                    .when(section == self.section, |button| button.primary());
                if section == Section::LocalAccess && !cfg!(feature = "local-web") {
                    button
                        .disabled(true)
                        .tooltip(tr("Обновите на версию с поддержкой local-web"))
                } else {
                    button.on_click(cx.listener(move |view, _, _, cx| {
                        view.section = section;
                        view.scroll.set_offset(point(px(0.), px(0.)));
                        cx.notify();
                    }))
                }
            }));
        let content = match self.section {
            Section::Interface => self.interface_section(cx),
            Section::Reading => self.reading_section(window, cx),
            Section::Storage => self.storage_section(cx),
            Section::Connection => {
                section_panel(self.section.label(), cx).child(self.connection.clone())
            }
            Section::LocalAccess => {
                let panel = section_panel(self.section.label(), cx);
                #[cfg(feature = "local-web")]
                let panel = panel.children(self.local_access.clone());
                panel
            }
            Section::Account => self.account_section(cx),
            Section::About => self.about(cx),
        };
        v_flex()
            .size_full()
            .child(
                super::components::screen_header().child(super::components::section_heading(
                    super::components::back_button("settings-back").on_click(cx.listener(
                        |view, _, _, cx| {
                            view.back = true;
                            cx.notify();
                        },
                    )),
                    tr("Настройки"),
                )),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .when(!wide, |body| body.flex_col())
                    .child(menu)
                    .child(
                        div()
                            .id("settings-scroll")
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .p_4()
                            .child(content),
                    ),
            )
    }
}

/// Системный выбор каталога. Отмена не меняет состояние, ошибка передаётся как None.
pub(super) fn choose_folder<T: 'static>(
    cx: &mut Context<T>,
    chosen: impl FnOnce(&mut T, Option<PathBuf>, &mut Context<T>) + 'static,
) {
    let prompt = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(tr_static("Выбрать папку для CBZ").into()),
    });
    cx.spawn(async move |this, cx| {
        let dir = match prompt.await {
            Ok(Ok(Some(paths))) => paths.into_iter().next(),
            Ok(Ok(None)) => return,
            _ => None,
        };
        let _ = this.update(cx, |view, cx| chosen(view, dir, cx));
    })
    .detach();
}
