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

/// Настройки приложения. Несекретные поля; сериализуются в TOML.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Бэкенд хранения API-ключа.
    pub secret_backend: SecretBackend,
    /// Тема оформления (§9).
    pub theme: ThemeSetting,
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
fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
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
