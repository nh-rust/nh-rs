//! Несекретные настройки приложения (`settings.toml`).
//!
//! Секреты (API-ключ, парольная фраза) здесь никогда не хранятся — только выбор
//! хранилища ключа (§6.2 `AGENTS.md`), тема оформления (§9) и другие параметры.

use std::io::Write;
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
    /// Системное хранилище: Windows Credential Manager / Linux Secret Service.
    #[default]
    Keyring,
    /// Только Linux: файл, зашифрованный парольной фразой (формат age).
    PassphraseFile,
    /// Ключ живёт только в памяти до закрытия приложения.
    Session,
}

/// Тема оформления (§9 `AGENTS.md`).
///
/// Выбор записывается в `settings.toml` (это несекретно). «Системной» темы нет:
/// `ThemeMode` в gpui-component содержит только Light/Dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSetting {
    /// Тёмная тема (§9): фон `#121212`, акцент `#ED2553`.
    #[default]
    Dark,
    /// Светлая тема (§9): фон `#FFFFFF`, акцент `#D81B60`.
    Light,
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Бэкенд хранения API-ключа.
    pub secret_backend: SecretBackend,
    /// Тема оформления (§9).
    pub theme: ThemeSetting,
    /// Пресет фильтров каталога/поиска (этап 7b).
    pub filters: Filters,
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
            secret_backend: SecretBackend::Session,
            theme: ThemeSetting::Light,
            filters: Filters::default(),
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        assert!(text.contains("session"));
        assert!(text.contains("light"));
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.secret_backend, SecretBackend::Session);
        assert_eq!(back.theme, ThemeSetting::Light);
    }

    #[test]
    fn missing_fields_fall_back_to_default() {
        let settings: Settings = toml::from_str("").unwrap();
        assert_eq!(settings.secret_backend, SecretBackend::Keyring);
        assert_eq!(settings.theme, ThemeSetting::Dark);
        assert_eq!(settings.filters, Filters::default());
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
            },
            ..Default::default()
        };
        let text = toml::to_string_pretty(&settings).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.filters, settings.filters);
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
