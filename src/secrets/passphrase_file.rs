//! Запасное хранилище ключа для Linux: файл `api-key.age`, зашифрованный
//! парольной фразой пользователя (§6.2 `AGENTS.md`).
//!
//! Формат — стандартный age (scrypt + ChaCha20-Poly1305), собственная
//! криптография запрещена. Файл лежит в `ProjectDirs::data_dir()`, запись
//! атомарная: `tempfile` в том же каталоге → `rename`. Права: 0700 на
//! каталог, 0600 на файл — выставляются до записи данных.
//!
//! Шифрование и расшифровка (scrypt намеренно медленный, ~1 секунда) —
//! блокирующие; UI вызывает их только из `background_executor`.
//!
//! Тесты используют [`PassphraseFileStore::with_path`] во временном
//! каталоге — реальные XDG-каталоги не трогаются.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroize;

use super::{SecretStore, SecretsError};

/// Имя зашифрованного файла ключа в `data_dir()`.
pub const KEY_FILE_NAME: &str = "api-key.age";

/// Минимальная длина парольной фразы (§6.2).
pub const MIN_PASSPHRASE_LEN: usize = 8;

/// Рекомендуемая длина парольной фразы (показываем в UI).
pub const RECOMMENDED_PASSPHRASE_LEN: usize = 12;

/// Зашифрованный файл ключа с парольной фразой (только Linux).
pub struct PassphraseFileStore {
    path: PathBuf,
}

impl PassphraseFileStore {
    /// Создаёт хранилище по умолчанию: `data_dir()/api-key.age`.
    ///
    /// `None`, если каталог данных недоступен — UI предлагает запасной
    /// вариант (§6.2).
    pub fn new() -> Option<Self> {
        let dirs = crate::settings::Settings::project_dirs()?;
        Some(Self::with_path(dirs.data_dir().join(KEY_FILE_NAME)))
    }

    /// Хранилище с явным путём (используется в тестах).
    pub fn with_path(path: PathBuf) -> Self {
        Self { path }
    }

    /// Путь к файлу ключа.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Проверяет minLength парольной фразы (§6.2: минимум 8 символов).
    pub fn validate_passphrase(passphrase: &SecretString) -> Result<(), SecretsError> {
        if passphrase.expose_secret().chars().count() < MIN_PASSPHRASE_LEN {
            return Err(SecretsError::PassphraseTooShort);
        }
        Ok(())
    }

    /// Шифрует ключ парольной фразой и атомарно записывает в файл.
    ///
    /// Блокирующая операция (scrypt): вызывать из фонового исполнителя.
    pub fn encrypt_to(
        &self,
        key: &SecretString,
        passphrase: &SecretString,
    ) -> Result<(), SecretsError> {
        Self::validate_passphrase(passphrase)?;
        let encrypted = age::encrypt(
            &age::scrypt::Recipient::new(passphrase.clone()),
            key.expose_secret().as_bytes(),
        )
        .map_err(|err| SecretsError::Encrypt(err.to_string()))?;
        self.write_file(encrypted.as_slice())
    }

    /// Расшифровывает файл ключа. Блокирующая операция (scrypt): вызывать
    /// из фонового исполнителя.
    ///
    /// Неверная фраза или повреждённый файл → [`SecretsError::Decrypt`]
    /// (без технических деталей: UI показывает «Неверный пароль»).
    pub fn decrypt_from(&self, passphrase: &SecretString) -> Result<SecretString, SecretsError> {
        let encrypted = self.read_file()?;
        let mut decrypted = age::decrypt(
            &age::scrypt::Identity::new(passphrase.clone()),
            encrypted.as_slice(),
        )
        .map_err(|_| SecretsError::Decrypt)?;
        let text = String::from_utf8(decrypted.to_vec()).map_err(|_| SecretsError::Decrypt)?;
        decrypted.zeroize();
        Ok(SecretString::from(text))
    }

    /// Удаляет файл ключа («Забыл пароль», «Выйти»).
    pub fn delete_file(&self) -> Result<(), SecretsError> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(SecretsError::FileIo(err)),
        }
    }

    /// Читает зашифрованные байты файла.
    fn read_file(&self) -> Result<Vec<u8>, SecretsError> {
        let mut file = std::fs::File::open(&self.path).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                SecretsError::FileNotFound
            } else {
                SecretsError::FileIo(err)
            }
        })?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// Атомарно пишет зашифрованные байты: `tempfile` в том же каталоге →
    /// `persist` (rename). Права 0700 на каталог и 0600 на файл выставляются
    /// до записи данных (§6.2).
    fn write_file(&self, bytes: &[u8]) -> Result<(), SecretsError> {
        use std::os::unix::fs::PermissionsExt;

        let dir = self.path.parent().ok_or_else(|| {
            SecretsError::FileIo(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "нет родителя у пути файла ключа",
            ))
        })?;
        std::fs::create_dir_all(dir)?;
        // Каталог 0700 — до записи данных.
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;

        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        // Файл 0600 — до записи данных.
        tmp.as_file_mut()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
        tmp.write_all(bytes)?;
        tmp.flush()?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path)
            .map_err(|err| SecretsError::FileIo(err.error))?;
        Ok(())
    }
}

impl Default for PassphraseFileStore {
    fn default() -> Self {
        Self::new().expect("каталог данных доступен")
    }
}

/// Реализация [`SecretStore`] для файла с парольной фразой в памяти.
///
/// Фраза хранится как [`SecretString`] (затирается при drop) и используется
/// при каждом чтении/записи. UI вызывает [`get`](SecretStore::get) и
/// [`set`](SecretStore::set) только из фонового исполнителя (scrypt ~1 с).
pub struct PassphraseFileSession {
    store: PassphraseFileStore,
    passphrase: SecretString,
}

impl PassphraseFileSession {
    /// Создаёт сессию с парольной фразой (проверяет minLength).
    pub fn new(store: PassphraseFileStore, passphrase: SecretString) -> Result<Self, SecretsError> {
        PassphraseFileStore::validate_passphrase(&passphrase)?;
        Ok(Self { store, passphrase })
    }

    /// Путь к файлу ключа.
    pub fn path(&self) -> &Path {
        self.store.path()
    }
}

impl SecretStore for PassphraseFileSession {
    fn get(&self) -> Result<Option<SecretString>, SecretsError> {
        if !self.store.path().exists() {
            return Ok(None);
        }
        self.store.decrypt_from(&self.passphrase).map(Some)
    }

    fn set(&self, key: &SecretString) -> Result<(), SecretsError> {
        self.store.encrypt_to(key, &self.passphrase)
    }

    fn delete(&self) -> Result<(), SecretsError> {
        self.store.delete_file()
    }
}

/// Создаёт сессионное хранилище из стора и фразы (для UI и `store_for_backend`).
pub fn session_from(
    store: PassphraseFileStore,
    passphrase: SecretString,
) -> Result<Arc<dyn SecretStore>, SecretsError> {
    Ok(Arc::new(PassphraseFileSession::new(store, passphrase)?))
}

/// Создаёт сессию по фразе для хранилища по умолчанию (`data_dir()/api-key.age`).
///
/// Используется Onboarding-экраном для бэкенда `passphrase_file`.
pub fn session_from_default(
    passphrase: SecretString,
) -> Result<Arc<dyn SecretStore>, SecretsError> {
    let store = PassphraseFileStore::new().ok_or(SecretsError::FileIo(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "каталог данных недоступен",
    )))?;
    session_from(store, passphrase)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> (PassphraseFileStore, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(KEY_FILE_NAME);
        (PassphraseFileStore::with_path(path), dir)
    }

    #[test]
    fn roundtrip_encrypt_decrypt() {
        let (store, _dir) = temp_store();
        let key = SecretString::from("test-key-value-1234567890".to_string());
        let passphrase = SecretString::from("correct horse battery staple".to_string());

        store.encrypt_to(&key, &passphrase).expect("encrypt");
        let decrypted = store.decrypt_from(&passphrase).expect("decrypt");
        assert_eq!(decrypted.expose_secret(), "test-key-value-1234567890");
    }

    #[test]
    fn wrong_passphrase_fails() {
        let (store, _dir) = temp_store();
        let key = SecretString::from("test-key-value".to_string());
        store
            .encrypt_to(&key, &SecretString::from("right passphrase".to_string()))
            .expect("encrypt");

        let result = store.decrypt_from(&SecretString::from("wrong passphrase".to_string()));
        assert!(matches!(result, Err(SecretsError::Decrypt)));
    }

    #[test]
    fn short_passphrase_rejected() {
        let (store, _dir) = temp_store();
        let key = SecretString::from("test-key-value".to_string());
        let result = store.encrypt_to(&key, &SecretString::from("short".to_string()));
        assert!(matches!(result, Err(SecretsError::PassphraseTooShort)));
    }

    #[test]
    fn file_permissions_are_0600() {
        let (store, _dir) = temp_store();
        let key = SecretString::from("test-key-value".to_string());
        store
            .encrypt_to(&key, &SecretString::from("correct passphrase".to_string()))
            .expect("encrypt");

        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(store.path())
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "файл ключа должен быть 0600");
    }

    #[test]
    fn plaintext_key_not_in_file() {
        let (store, _dir) = temp_store();
        let key_value = "test-key-value-1234567890";
        let key = SecretString::from(key_value.to_string());
        store
            .encrypt_to(&key, &SecretString::from("correct passphrase".to_string()))
            .expect("encrypt");

        let bytes = std::fs::read(store.path()).expect("read file");
        assert!(
            !bytes
                .windows(key_value.len())
                .any(|window| window == key_value.as_bytes()),
            "ключ не должен лежать в открытом виде в файле"
        );
    }

    #[test]
    fn missing_file_gets_none() {
        let (store, _dir) = temp_store();
        let session =
            PassphraseFileSession::new(store, SecretString::from("correct passphrase".to_string()))
                .expect("session");
        let result = session.get().expect("get");
        assert!(result.is_none(), "нет файла — нет ключа");
    }

    #[test]
    fn delete_removes_file() {
        let (store, _dir) = temp_store();
        let key = SecretString::from("test-key-value".to_string());
        store
            .encrypt_to(&key, &SecretString::from("correct passphrase".to_string()))
            .expect("encrypt");
        assert!(store.path().exists());

        store.delete_file().expect("delete");
        assert!(!store.path().exists(), "файл должен быть удалён");
    }

    #[test]
    fn validate_passphrase_bounds() {
        assert!(
            PassphraseFileStore::validate_passphrase(&SecretString::from("7chars!".to_string()))
                .is_err()
        );
        assert!(
            PassphraseFileStore::validate_passphrase(&SecretString::from("8chars!!".to_string()))
                .is_ok()
        );
        assert!(
            PassphraseFileStore::validate_passphrase(&SecretString::from(
                "12charspassphrase!".to_string()
            ))
            .is_ok()
        );
    }
}
