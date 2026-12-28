//! Хранилище API-ключа (§6 `AGENTS.md`).
//!
//! Единственное место, где приложение работает с ключом. Бэкенды:
//!
//! - **keyring** — системное хранилище (Windows Credential Manager /
//!   Linux Secret Service). На Linux — синхронный `dbus-secret-service`.
//! - **passphrase_file** — только Linux: файл `api-key.age` в `data_dir()`,
//!   зашифрованный парольной фразой пользователя (формат age, scrypt +
//!   ChaCha20-Poly1305). Реализован в [`passphrase_file`].
//! - **session** — ключ живёт только в памяти до закрытия приложения.
//!
//! Бэкенд выбирается по [`crate::settings::Settings::secret_backend`];
//! чтение ключа — ленивое, валидация — на UI-слое (при 401/403).

pub mod error;

#[cfg(target_os = "linux")]
pub mod passphrase_file;

use std::sync::{Arc, Mutex};

use secrecy::{ExposeSecret, SecretString};

pub use error::SecretsError;

use crate::settings::SecretBackend;

/// Идентификатор записи в системном хранилище (§0 `AGENTS.md`).
pub const KEYRING_SERVICE_ID: &str = "com.skadi-project.nh-rs";
/// Имя записи ключа в системном хранилище.
pub const KEYRING_USER: &str = "api-key";

/// Хранилище API-ключа.
///
/// Реализации:
/// - [`KeyringStore`] — системное хранилище (кроссплатформенно);
/// - [`SessionStore`] — ключ только в памяти;
/// - [`passphrase_file::PassphraseFileSession`] — только Linux, файл age
///   с парольной фразой в памяти.
pub trait SecretStore: Send + Sync {
    /// Читает ключ. `Ok(None)` — записи нет (нужен Onboarding).
    ///
    /// Ошибки доступа (`NoStorageAccess`, `PlatformFailure`, ...) —
    /// [`SecretsError::StorageUnavailable`]: UI предлагает запасные
    /// варианты (§6 `AGENTS.md`).
    fn get(&self) -> Result<Option<SecretString>, SecretsError>;

    /// Сохраняет ключ.
    fn set(&self, key: &SecretString) -> Result<(), SecretsError>;

    /// Удаляет ключ («Выйти» в настройках, §6.2).
    fn delete(&self) -> Result<(), SecretsError>;
}

/// Системное хранилище: Windows Credential Manager / Linux Secret Service.
///
/// На Linux — синхронный `dbus-secret-service` (feature `sync-secret-service`),
/// на Windows — нативный Credential Manager (feature `windows-native`).
pub struct KeyringStore {
    entry: Arc<keyring::Entry>,
}

impl KeyringStore {
    /// Создаёт хранилище для записи `KEYRING_SERVICE_ID / KEYRING_USER`.
    ///
    /// `None`, если запись в системном хранилище инициализировать нельзя —
    /// вызывающий код предлагает запасной вариант (§6.2 `AGENTS.md`).
    pub fn new() -> Option<Self> {
        Self::for_entry(KEYRING_USER)
    }

    /// Отдельная запись в системном хранилище приложения.
    pub(crate) fn for_entry(name: &str) -> Option<Self> {
        let entry = keyring::Entry::new(KEYRING_SERVICE_ID, name).ok()?;
        Some(Self {
            entry: Arc::new(entry),
        })
    }

    fn classify(err: &keyring::Error) -> SecretsError {
        match err {
            keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_) => {
                SecretsError::StorageUnavailable
            }
            _ => SecretsError::StoreFailed,
        }
    }
}

impl SecretStore for KeyringStore {
    fn get(&self) -> Result<Option<SecretString>, SecretsError> {
        match self.entry.get_password() {
            Ok(password) => Ok(Some(SecretString::from(password))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(Self::classify(&err)),
        }
    }

    fn set(&self, key: &SecretString) -> Result<(), SecretsError> {
        // expose_secret — только здесь, в момент построения записи (§6).
        self.entry
            .set_password(key.expose_secret())
            .map_err(|err| Self::classify(&err))
    }

    fn delete(&self) -> Result<(), SecretsError> {
        match self.entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(SecretsError::DeleteFailed),
        }
    }
}

/// Ключ только в памяти до закрытия приложения (§6.2, вариант «Не сохранять»).
///
/// `SecretString` затирается при drop (`ZeroizeOnDrop`).
#[derive(Default)]
pub struct SessionStore {
    key: Mutex<Option<SecretString>>,
}

impl SessionStore {
    /// Создаёт пустое сессионное хранилище.
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for SessionStore {
    fn get(&self) -> Result<Option<SecretString>, SecretsError> {
        Ok(self.key.lock().expect("session store poisoned").clone())
    }

    fn set(&self, key: &SecretString) -> Result<(), SecretsError> {
        *self.key.lock().expect("session store poisoned") = Some(key.clone());
        Ok(())
    }

    fn delete(&self) -> Result<(), SecretsError> {
        *self.key.lock().expect("session store poisoned") = None;
        Ok(())
    }
}

/// Читает ключ из системного хранилища (keyring) — проверка при старте (§6).
///
/// Блокирующий вызов (D-Bus / Credential Manager): запускать из
/// `background_executor` (§7). `Ok(None)` — записи нет (нужен Onboarding);
/// [`SecretsError::StorageUnavailable`] — хранилище недоступно (§6.2: экран
/// выбора хранилища).
pub fn read_keyring_key() -> Result<Option<SecretString>, SecretsError> {
    match store_for_backend(SecretBackend::Keyring) {
        Some(store) => store.get(),
        None => Err(SecretsError::StorageUnavailable),
    }
}

/// Удаляет сохранённый ключ согласно бэкенду (§6.2 «Выйти», ленивая
/// валидация 401/403).
///
/// Блокирующий вызов: запускать из `background_executor` (§7). Ошибки
/// только логируются: пользователь уже «вышел», техническая деталь
/// удаления не нужна (и не должна содержать ключ, §6).
///
/// `session`: ключ жил только в памяти временного хранилища и затирается при
/// drop — делать нечего.
pub fn delete_stored_key(backend: SecretBackend) {
    match backend {
        SecretBackend::Keyring => {
            if let Some(store) = store_for_backend(SecretBackend::Keyring) {
                if let Err(err) = store.delete() {
                    tracing::warn!(%err, "не удалось удалить ключ из системного хранилища");
                }
            } else {
                tracing::warn!("системное хранилище недоступно — ключ не удалён");
            }
        }
        #[cfg(target_os = "linux")]
        SecretBackend::PassphraseFile => match passphrase_file::PassphraseFileStore::new() {
            Some(store) => {
                if let Err(err) = store.delete_file() {
                    tracing::warn!(%err, "не удалось удалить api-key.age");
                }
            }
            None => tracing::warn!("каталог данных недоступен — api-key.age не найден"),
        },
        // Вне Linux passphrase_file недоступен (§6.2); AppView передаёт
        // эффективный бэкенд, но match должен быть полным.
        #[cfg(not(target_os = "linux"))]
        SecretBackend::PassphraseFile => {
            tracing::warn!("passphrase_file недоступен вне Linux");
        }
        SecretBackend::Session => {
            // Ключ сессионного хранилища живёт в памяти и затирается при drop.
            tracing::debug!("session: ключ затирается при drop, удаление не требуется");
        }
    }
}

/// Создаёт бэкенд по выбору из настроек.
///
/// Возвращает `None`, если бэкенд недоступен на текущей ОС (например,
/// `PassphraseFile` вне Linux) или не инициализируется — вызывающий код
/// должен показать экран выбора хранилища (§6.2).
pub fn store_for_backend(backend: SecretBackend) -> Option<Arc<dyn SecretStore>> {
    match backend {
        SecretBackend::Keyring => {
            KeyringStore::new().map(|store| Arc::new(store) as Arc<dyn SecretStore>)
        }
        #[cfg(target_os = "linux")]
        SecretBackend::PassphraseFile => None, // фраза запрашивается на экране
        // Вне Linux passphrase_file недоступен (§6.2): бэкенда нет.
        #[cfg(not(target_os = "linux"))]
        SecretBackend::PassphraseFile => None,
        SecretBackend::Session => Some(Arc::new(SessionStore::default())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Заведомо фиктивный ключ для проверки утечек (§11).
    const FAKE_KEY: &str = "leak-test-key-DO-NOT-PRINT-9f3a7c";

    /// Сообщения [`SecretsError`] — фикстированные, без технических деталей
    /// и без значения ключа (§6, §11).
    #[test]
    fn secrets_errors_do_not_leak_key() {
        let errors = vec![
            SecretsError::StorageUnavailable,
            SecretsError::StoreFailed,
            SecretsError::DeleteFailed,
            SecretsError::FileNotFound,
            SecretsError::FileIo(std::io::Error::other("io detail")),
            SecretsError::Decrypt,
            SecretsError::Encrypt("age error".into()),
            SecretsError::PassphraseTooShort,
            SecretsError::NotConfigured,
        ];
        for error in errors {
            let display = format!("{error}");
            let debug = format!("{error:?}");
            assert!(
                !display.contains(FAKE_KEY) && !debug.contains(FAKE_KEY),
                "ключ просочился в SecretsError: {display} / {debug}"
            );
            // Сообщения не пустые — пользователю есть что показать.
            assert!(!display.is_empty());
        }
    }

    /// Сессионное хранилище: set → get → delete (§6.2, вариант «Не сохранять»).
    #[test]
    fn session_store_roundtrip() {
        let store = SessionStore::new();
        let key = SecretString::from(FAKE_KEY.to_string());

        assert!(
            store.get().unwrap().is_none(),
            "стартовое состояние — пусто"
        );

        store.set(&key).unwrap();
        let read_back = store.get().unwrap().expect("ключ должен сохраниться");
        use secrecy::ExposeSecret;
        assert_eq!(read_back.expose_secret(), FAKE_KEY);

        store.delete().unwrap();
        assert!(store.get().unwrap().is_none(), "после delete — пусто");
    }

    /// `store_for_backend(Session)` возвращает рабочий trait-объект.
    #[test]
    fn store_for_backend_session() {
        let store = store_for_backend(SecretBackend::Session).expect("session доступен всегда");
        let key = SecretString::from(FAKE_KEY.to_string());
        store.set(&key).unwrap();
        use secrecy::ExposeSecret;
        assert_eq!(store.get().unwrap().unwrap().expose_secret(), FAKE_KEY);
    }
}
