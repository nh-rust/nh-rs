# Security

> English translation of [SECURITY.md](SECURITY.md). This document is AI-assisted and may contain errors.

nh-rs never stores an API key in plaintext. The key is kept as `SecretString` in memory and is only exposed when an authorization header or a storage record is built.

## Storage backends

| Backend | Platform | Storage |
| --- | --- | --- |
| `keyring` | Windows | Credential Manager |
| `keyring` | Linux | Secret Service, such as GNOME Keyring or KWallet |
| `passphrase_file` | Linux | `api-key.age`, encrypted with an age passphrase |
| `session` | All | Memory until the application exits |

The keyring service ID is `com.skadi-project.nh-rs` and the entry name is `api-key`.

The Linux passphrase file uses age with scrypt and ChaCha20-Poly1305. The passphrase is entered twice when the backend is created and again on each startup. It is never saved. A passphrase cannot be recovered; “Forgot password” deletes the encrypted file and asks for the API key again. The file is written atomically with restrictive permissions.

There is no silent fallback from the system keyring. The user chooses retry, encrypted file or session storage explicitly. Windows has no passphrase-file fallback.

## Key handling rules

- API keys are not written to logs, errors, panic messages, settings, image caches or ordinary temporary files.
- Authorization headers are marked sensitive with `HeaderValue::set_sensitive(true)`.
- HTTP logging is not configured to expose headers.
- Logout deletes the selected backend record.
- A 401/403 response removes the stored key in the background and returns to onboarding.

## Threat model

The design protects keys from accidental exposure in project files, logs and normal application storage. It does not protect against a keylogger, a malicious process with access to the running user session, a compromised unlocked OS credential store, or an offline passphrase attack against a stolen age file. Network traffic relies on TLS. The application does not bypass Cloudflare or content protections.

Security tests check debug/display output, storage round trips, age file permissions, plaintext absence and API error handling. Tests use fake keys only.
