//! Несекретные настройки приложения (`settings.toml`).
//!
//! Секреты (API-ключ, парольная фраза) здесь никогда не хранятся — только выбор
//! хранилища ключа (§6.2 `AGENTS.md`), тема оформления (§9) и другие параметры.

use std::io::Write;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

/// Хранилище API-ключа (§6.2 `AGENTS.md`).
///
/// Выбор записывается в `settings.toml` (это несекретно). Если выбрано не
/// `keyring`, при старте keyring не опрашивается.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretBackend {
    /// Системное хранилище: Windows Credential Manager / Linux Secret
    /// Service / macOS Keychain.
    #[default]
    Keyring,
    /// Только Linux: файл, зашифрованный парольной фразой (формат age).
    PassphraseFile,
    /// Ключ живёт только в памяти до закрытия приложения.
    Session,
}

/// Тема оформления приложения. Выбор записывается в `settings.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSetting {
    /// Тёмная тема (§9): фон `#121212`, акцент `#ED2553`.
    #[default]
    Dark,
    /// Светлая тема (§9): фон `#FFFFFF`, акцент `#D81B60`.
    Light,
    /// Чёрная тема для OLED-дисплеев.
    Amoled,
    /// Тёплая светлая тема.
    Sepia,
    /// Тёмная синяя тема.
    Midnight,
    /// Светлая розовая тема.
    Sakura,
    /// Приглушённая тёмная зелёная тема.
    Matcha,
}

/// Язык интерфейса. `System` использует язык ОС и откатывается к English,
/// если язык не поддерживается.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguageSetting {
    #[default]
    System,
    Russian,
    English,
}

/// Режим чтения в ридере (этап 8b, §8 `AGENTS.md`).
///
/// Выбор записывается в `settings.toml` (это несекретно) и применяется сразу:
/// переключатели — в шапке ридера.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReaderMode {
    /// Вертикальная прокрутка всех страниц (по умолчанию, §8).
    #[default]
    Continuous,
    /// Одна страница за раз с кнопками «‹ Назад» / «Далее ›».
    Page,
}

/// Масштаб интерфейса приложения.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiScale {
    #[default]
    Percent100,
    Percent125,
    Percent150,
}
impl UiScale {
    pub const ALL: [Self; 3] = [Self::Percent100, Self::Percent125, Self::Percent150];
    pub const fn percent(self) -> u32 {
        match self {
            Self::Percent100 => 100,
            Self::Percent125 => 125,
            Self::Percent150 => 150,
        }
    }
    pub const fn rem_size(self) -> f32 {
        16. * self.percent() as f32 / 100.
    }
    pub const fn factor(self) -> f32 {
        self.percent() as f32 / 100.
    }
}

/// Пользовательский пресет фильтров (этап 7b, §3 «на все действия»).
///
/// Несекретный: хранится в `settings.toml`. Пока пресет ограничивает выборку
/// (задан язык или исключения), каталог переключается на `/search` с
/// компилированной строкой запроса ([`compile`](Self::compile)); сортировка
/// передаётся параметром `sort` запросам `/search` и `/galleries/tagged`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filters {
    /// Язык (например, `english`): компилируется в `language:<lang>`.
    pub language: Option<String>,
    /// Исключённые теги (слаги): каждый компилируется в `-tag:<slug>`.
    pub exclude_tags: Vec<String>,
    /// Сортировка (словарь сервиса, например `popular`, `date`): параметр
    /// запроса `sort`. Пустое значение не ограничивает выборку.
    pub sort: Option<String>,
    /// Ограничение по объёму работы.
    pub pages: Option<PageFilter>,
}

/// Числовое ограничение API `pages:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageFilter {
    /// Условие сравнения.
    pub op: PageOp,
    /// Порог в страницах.
    pub count: u32,
}

/// Допустимые сравнения количества страниц.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PageOp {
    Greater,
    AtLeast,
    Less,
    AtMost,
    #[default]
    Equal,
}
impl PageOp {
    pub(crate) const ALL: [Self; 5] = [
        Self::Greater,
        Self::AtLeast,
        Self::Less,
        Self::AtMost,
        Self::Equal,
    ];
    pub(crate) fn symbol(self) -> &'static str {
        match self {
            Self::Greater => ">",
            Self::AtLeast => ">=",
            Self::Less => "<",
            Self::AtMost => "<=",
            Self::Equal => "=",
        }
    }
}

impl Filters {
    /// Компилирует пресет в строку запроса `/search` (синтаксис §2.2):
    /// `language:<lang>` и `-tag:<slug>` для каждого исключения через пробел.
    ///
    /// Возвращает `None`, если пресет не ограничивает выборку (нет ни языка,
    /// ни исключений): каталог в этом случае остаётся на `GET /galleries`.
    pub fn compile(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        if let Some(lang) = self
            .language
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            parts.push(format!("language:{lang}"));
        }
        for slug in self
            .exclude_tags
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            parts.push(format!("-tag:{slug}"));
        }
        if let Some(pages) = self.pages {
            parts.push(format!("pages:{}{}", pages.op.symbol(), pages.count));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" "))
        }
    }

    /// Ограничивает ли пресет выборку (язык или исключения заданы).
    pub fn is_active(&self) -> bool {
        self.compile().is_some()
    }

    /// Значение параметра `sort` (обрезанное; `None` — не задана).
    pub fn sort_param(&self) -> Option<String> {
        self.sort
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }
}

/// Настройки приложения. Несекретные поля; сериализуются в TOML.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Бэкенд хранения API-ключа.
    pub secret_backend: SecretBackend,
    /// Режим и адрес прокси, без пароля.
    pub proxy: crate::network::ProxySettings,
    /// Тема оформления (§9).
    pub theme: ThemeSetting,
    /// Накладывать мягкий оттенок темы на изображения страниц в ридере.
    pub page_tint_enabled: bool,
    /// Язык интерфейса: системный, русский или английский.
    pub language: LanguageSetting,
    /// Масштаб интерфейса (100/125/150%).
    pub ui_scale: UiScale,
    /// Пресет фильтров каталога/поиска (этап 7b).
    pub filters: Filters,
    /// Режим чтения в ридере (этап 8b).
    pub reader_mode: ReaderMode,
    /// RTL-режим (этап 8b): в постраничном режиме порядок кнопок навигации
    /// разворачивается (справа налево). В вертикальной прокрутке направление
    /// не проявляется (см. `docs/USER_GUIDE.md`).
    pub reader_rtl: bool,
    /// Показывать декоративные UI-анимации.
    pub animations_enabled: bool,
    /// System tray and login startup preferences.
    pub tray: TraySettings,
    /// Preferred local web address. Kept when switching to the standard edition.
    pub local_web_default_address: Option<Ipv4Addr>,
    /// Компактное отображение каталога, поиска и подборок.
    pub catalog_dense: bool,
    /// Увеличенный вдвое размер миниатюр страниц на экране деталей.
    pub details_previews_large: bool,
    /// Начальная папка для диалога сохранения CBZ.
    pub export_dir: Option<PathBuf>,
    /// Сохранять в выбранную папку без запроса пути.
    pub export_skip_prompt: bool,
    /// Сортировки справочника тегов по каждой вкладке.
    pub tag_sorts: std::collections::BTreeMap<String, TagSort>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            secret_backend: SecretBackend::default(),
            proxy: crate::network::ProxySettings::default(),
            theme: ThemeSetting::default(),
            page_tint_enabled: true,
            language: LanguageSetting::default(),
            ui_scale: UiScale::default(),
            filters: Filters::default(),
            reader_mode: ReaderMode::default(),
            reader_rtl: false,
            animations_enabled: true,
            tray: TraySettings::default(),
            local_web_default_address: None,
            catalog_dense: false,
            details_previews_large: false,
            export_dir: None,
            export_skip_prompt: false,
            tag_sorts: std::collections::BTreeMap::new(),
        }
    }
}

/// Optional desktop integration; older settings keep all options off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct TraySettings {
    /// Register a tray icon for this session.
    pub enabled: bool,
    /// Keep the app running after the desktop window closes.
    pub close_to_tray: bool,
    /// Start nh-rs when the user logs into the desktop.
    pub autostart: bool,
}

/// Способ сортировки тегов в конкретной вкладке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagSort {
    #[default]
    Popularity,
    Alphabetical,
}

/// Ошибка записи настроек.
#[derive(Debug, thiserror::Error)]
#[error("не удалось записать settings.toml: {0}")]
pub struct SaveError(#[source] std::io::Error);

impl From<std::io::Error> for SaveError {
    fn from(err: std::io::Error) -> Self {
        Self(err)
    }
}

impl Settings {
    /// Явный путь или системная папка загрузок.
    pub fn export_folder(&self) -> Option<PathBuf> {
        self.export_dir.clone().or_else(|| {
            directories::UserDirs::new()?
                .download_dir()
                .map(Path::to_owned)
        })
    }
    /// Каталоги проекта nh-rs (конфиг, данные, кэш).
    pub fn project_dirs() -> Option<ProjectDirs> {
        ProjectDirs::from("", "skadi-project", "nh-rs")
    }

    /// Путь к `settings.toml`.
    pub fn config_path() -> Option<PathBuf> {
        Self::project_dirs().map(|dirs| dirs.config_dir().join("settings.toml"))
    }

    /// Загружает настройки. Отсутствующий или битый файл — значения по умолчанию
    /// (приложение не должно падать из-за настроек).
    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            tracing::warn!("каталог конфигурации недоступен — используются настройки по умолчанию");
            return Self::default();
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str(&text) {
                Ok(settings) => settings,
                Err(err) => {
                    tracing::warn!(
                        %err,
                        path = %path.display(),
                        "битый settings.toml — используются значения по умолчанию"
                    );
                    Self::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(err) => {
                tracing::warn!(
                    %err,
                    path = %path.display(),
                    "не удалось прочитать settings.toml — используются значения по умолчанию"
                );
                Self::default()
            }
        }
    }

    /// Атомарно записывает настройки: временный файл в том же каталоге + rename.
    pub fn save(&self) -> Result<(), SaveError> {
        let path = Self::config_path().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "каталог конфигурации недоступен",
            )
        })?;
        let text = toml::to_string_pretty(self)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        atomic_write(&path, text.as_bytes()).map_err(SaveError)
    }

    /// Записывает настройки режимов чтения (этап 8b): читает текущий
    /// `settings.toml`, меняет `reader_mode` / `reader_rtl` и сохраняет.
    /// Переключатели в шапке ридера вызывают это — применяется сразу и
    /// переживает перезапуск.
    pub fn save_reader_settings(mode: ReaderMode, rtl: bool) -> Result<(), SaveError> {
        let mut settings = Self::load();
        settings.reader_mode = mode;
        settings.reader_rtl = rtl;
        settings.save()
    }

    /// Сохраняет плотность превью страниц на экране деталей.
    pub fn save_details_preview_size(large: bool) -> Result<(), SaveError> {
        let mut settings = Self::load();
        settings.details_previews_large = large;
        settings.save()
    }

    /// Сохраняет настройку декоративных UI-анимаций.
    pub fn save_animations_enabled(enabled: bool) -> Result<(), SaveError> {
        let mut settings = Self::load();
        settings.animations_enabled = enabled;
        settings.save()
    }
}

/// Атомарная запись файла: временный файл в том же каталоге → `rename`.
///
/// На Unix временный файл создаётся с правами 0600 до записи данных.
/// Используется и [`crate::store`] (книги закладок и истории чтения).
pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "нет родителя"))?;
    std::fs::create_dir_all(dir)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let tmp_path = dir.join(format!(".{file_name}.{}.tmp", std::process::id()));

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = match options.open(&tmp_path) {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            // Предыдущий запуск мог оставить временный файл: заменяем его.
            options.create(false).truncate(true).open(&tmp_path)?
        }
        Err(err) => return Err(err),
    };

    let result = (|| {
        file.write_all(bytes)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    drop(file);
    std::fs::rename(&tmp_path, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_backend_is_keyring() {
        assert_eq!(Settings::default().secret_backend, SecretBackend::Keyring);
    }

    #[test]
    fn default_theme_is_dark() {
        assert_eq!(Settings::default().theme, ThemeSetting::Dark);
    }

    #[test]
    fn serde_roundtrip() {
        let settings = Settings {
            tray: TraySettings {
                enabled: true,
                close_to_tray: true,
                autostart: false,
            },
            local_web_default_address: Some(Ipv4Addr::new(192, 168, 1, 42)),
            proxy: Default::default(),
            secret_backend: SecretBackend::Session,
            theme: ThemeSetting::Light,
            page_tint_enabled: true,
            language: LanguageSetting::English,
            ui_scale: UiScale::Percent125,
            filters: Filters::default(),
            reader_mode: ReaderMode::default(),
            reader_rtl: false,
            animations_enabled: true,
            catalog_dense: true,
            details_previews_large: true,
            export_skip_prompt: true,
            export_dir: Some(PathBuf::from("Books")),
            tag_sorts: Default::default(),
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        assert!(text.contains("session"));
        assert!(text.contains("light"));
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.secret_backend, SecretBackend::Session);
        assert_eq!(back.theme, ThemeSetting::Light);
        assert_eq!(back.language, LanguageSetting::English);
        assert_eq!(back.ui_scale, UiScale::Percent125);
        assert_eq!(back.tray, settings.tray);
        assert_eq!(
            back.local_web_default_address,
            settings.local_web_default_address
        );
        assert!(back.catalog_dense);
        assert!(back.details_previews_large);
        assert!(back.export_skip_prompt);
        assert_eq!(back.export_dir, settings.export_dir);
    }

    #[test]
    fn missing_fields_fall_back_to_default() {
        let settings: Settings = toml::from_str("").unwrap();
        assert_eq!(settings.secret_backend, SecretBackend::Keyring);
        assert_eq!(settings.theme, ThemeSetting::Dark);
        assert_eq!(settings.language, LanguageSetting::System);
        assert_eq!(settings.filters, Filters::default());
        assert_eq!(settings.reader_mode, ReaderMode::Continuous);
        assert!(!settings.reader_rtl);
        assert!(settings.animations_enabled);
        assert_eq!(settings.tray, TraySettings::default());
        assert_eq!(settings.local_web_default_address, None);
        assert_eq!(settings.ui_scale, UiScale::Percent100);
    }

    /// Режимы чтения (этап 8b): переживают TOML roundtrip.
    #[test]
    fn reader_settings_survive_toml_roundtrip() {
        let settings = Settings {
            reader_mode: ReaderMode::Page,
            reader_rtl: true,
            ..Default::default()
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        assert!(text.contains("page"));
        assert!(text.contains("reader_rtl = true"));
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.reader_mode, ReaderMode::Page);
        assert!(back.reader_rtl);
    }

    #[test]
    fn animation_setting_survives_toml_roundtrip() {
        let settings = Settings {
            animations_enabled: false,
            ..Default::default()
        };
        let serialized = toml::to_string(&settings).unwrap();
        let restored: Settings = toml::from_str(&serialized).unwrap();
        assert!(!restored.animations_enabled);
    }

    /// Битое значение режима — ошибка десериализации файла; `Settings::load`
    /// в этом случае отдаёт значения по умолчанию с warn (ленивая политика:
    /// приложение не падает из-за настроек).
    #[test]
    fn unknown_reader_mode_is_rejected() {
        let err = toml::from_str::<Settings>("reader_mode = \"diagonal\"\n").unwrap_err();
        assert!(err.to_string().contains("diagonal"));
    }

    /// Пустой пресет не ограничивает выборку (этап 7b).
    #[test]
    fn empty_filters_are_not_active() {
        let filters = Filters::default();
        assert!(!filters.is_active());
        assert_eq!(filters.compile(), None);
        assert_eq!(filters.sort_param(), None);
    }

    /// Пресет компилируется в строку `/search`: язык + исключения (этап 7b).
    #[test]
    fn filters_compile_to_search_query() {
        let filters = Filters {
            language: Some("english".into()),
            exclude_tags: vec!["tag-1".into(), " ".into(), "group-2".into()],
            sort: Some("popular".into()),
            ..Default::default()
        };
        assert!(filters.is_active());
        assert_eq!(
            filters.compile().as_deref(),
            Some("language:english -tag:tag-1 -tag:group-2")
        );
        assert_eq!(filters.sort_param().as_deref(), Some("popular"));
    }

    /// Только сортировка не ограничивает выборку: каталог остаётся на
    /// `GET /galleries`, а `sort` используется в `/search` и `/galleries/tagged`.
    #[test]
    fn sort_only_does_not_activate_filters() {
        let filters = Filters {
            sort: Some("  date  ".into()),
            ..Default::default()
        };
        assert!(!filters.is_active());
        assert_eq!(filters.compile(), None);
        assert_eq!(filters.sort_param().as_deref(), Some("date"));
    }

    /// Пресет переживает перезапуск: запись в TOML и обратное чтение (этап 7b).
    #[test]
    fn filters_survive_toml_roundtrip() {
        let settings = Settings {
            filters: Filters {
                language: Some("japanese".into()),
                exclude_tags: vec!["tag-5".into()],
                sort: None,
                pages: Some(PageFilter {
                    op: PageOp::AtLeast,
                    count: 24,
                }),
            },
            ..Default::default()
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.filters, settings.filters);
    }

    #[test]
    fn page_ops_compile_with_language_and_exclusions() {
        for (op, suffix) in PageOp::ALL
            .into_iter()
            .zip([">24", ">=24", "<24", "<=24", "=24"])
        {
            let filters = Filters {
                pages: Some(PageFilter { op, count: 24 }),
                language: Some("english".into()),
                exclude_tags: vec!["test".into()],
                sort: None,
            };
            assert_eq!(
                filters.compile(),
                Some(format!("language:english -tag:test pages:{suffix}"))
            );
        }
    }

    #[test]
    fn atomic_write_replaces_content() {
        let dir = std::env::temp_dir().join(format!("nh-rs-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.toml");
        atomic_write(&path, b"first").unwrap();
        atomic_write(&path, b"second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "временный файл должен быть 0600");
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
