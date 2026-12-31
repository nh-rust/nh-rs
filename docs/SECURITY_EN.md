# Security

> English translation of [SECURITY.md](SECURITY.md). This document is AI-assisted and may contain errors.

This document describes how the application handles the API key. The implementation covers stages 2 and 6 (see `PLAN.md`): `secrets/` (keyring, `passphrase_file` and session), onboarding and storage-choice screens, key-leak tests, startup storage loading, lazy validation (401/403 → key removal) and logout. Since stage 4, key validation and API requests use `NhentaiClient` (reqwest + rustls), and the authorization header is marked with `set_sensitive(true)`.

Account favorites, comments and profiles use the API key only on documented routes; these requests hide server-error text. Avatars and GitHub Releases are downloaded without the key. Portable updates are checked against the SHA-256 digest and size published in the official GitHub repository metadata; this verifies download integrity but trusts the release publisher.

When publishing a comment, the application passes only the gallery URL with the `#comments` anchor to the default browser.

## Where the key is stored

The key is stored only in protected form. Plaintext storage (file, environment variable or config) is forbidden on every supported operating system.

| Backend (`secret_backend` in `settings.toml`) | Platform | Storage |
| --- | --- | --- |
| `keyring` (default) | Windows | Credential Manager (`keyring` + `windows-native`) |
| `keyring` | Linux | Secret Service (GNOME Keyring / KWallet, `sync-secret-service`) |
| `keyring` | macOS | Keychain (`keyring` + `apple-native`) |
| `passphrase_file` | Linux | `ProjectDirs::data_dir()/api-key.age`, age-encrypted with a passphrase |
| `session` | All | Memory only until the application exits (`SecretString` + zeroize) |

The keyring service ID is `com.skadi-project.nh-rs`; the entry name is `api-key`.

### `passphrase_file` fallback (Linux only)

- The standard age format is used (scrypt + ChaCha20-Poly1305, the `age` crate). Custom ciphers and KDFs are forbidden; no keyfile is stored next to the encrypted file.
- The passphrase is entered twice on the onboarding screen (passphrase + confirmation) when the backend is created. It must contain at least eight characters; 12 or more are recommended and shown in the placeholder. It exists only as a `SecretString` and is zeroized on drop.
- The passphrase cannot be recovered. **Forgot password** deletes `api-key.age` and clears the fields so a new API key can be entered.
- Writes are atomic: a `tempfile` in the same directory is persisted with `rename`; file mode 0600 and directory mode 0700 are set before data is written.
- The screen shows **Checking…** while validating the key and saving the file. The write after validation and file deletion via **Forgot password** run on the GPUI thread.
- Silent fallback is forbidden. When Secret Service is unavailable, the user explicitly chooses the backend and the screen explains the protection level: “the file’s protection depends entirely on the strength of your password.” The choice is stored in `settings.toml` (`secret_backend`).

## Key-handling rules

The proxy password is separate from the API key. Opt in to Credential Manager, Keychain, or Secret Service storage, or keep it in memory for the current session. `settings.toml` records the mode, address, port, username, and credential ID. Connection diagnostics do not send the API key. A failed manual proxy does not fall back to a direct connection. HTTP Basic credentials are not separately encrypted on the hop to an HTTP proxy; HTTPS uses TLS to the proxy. SOCKS5 authentication does not encrypt its credentials on its own.

In System mode on Linux, nh-rs reads GSettings without copying desktop-configured proxy credentials to its settings or keyring.

- The key is never logged (`tracing`) and never included in error messages, panic messages, crash reports or `Debug`/`Display` output of models and errors; unit tests verify this.
- In memory, the key is a `secrecy::SecretString`. `expose_secret()` is called only while building the authorization header or writing to storage (`KeyringStore::set`, `PassphraseFileStore::encrypt_to`).
- Authorization headers are marked with `HeaderValue::set_sensitive(true)`.
- reqwest logging is not enabled at levels that could reveal headers.
- The key is never written to `settings.toml`, the image cache or temporary files. The only exception is the encrypted `api-key.age` file.
- **Logout** in settings immediately closes account views, stops local access and releases the session key. `secrets::try_delete_stored_key` removes the keyring entry or `api-key.age` in the background. Ordinary window close and tray quit wait for deletion. Failure offers a retry on the same backend. Only success opens the sign-in form. Terminating the process before deletion can leave the previous key available on restart.

## Key lifecycle (stage 6, §6)

- **Startup:** only the keyring backend queries storage in the background executor (blocking D-Bus / Credential Manager / Keychain). A found key goes directly to the catalog with lazy validation; no entry opens onboarding; unavailable storage opens the storage-choice screen with **Retry**. In `session` mode, enter the key again. In `passphrase_file` mode, onboarding asks for the key, passphrase and confirmation to write the file again. Version 1.8.3 has no passphrase-only unlock screen.
- **Tray sign-out:** prompts for confirmation and quits only after successful removal of the saved key. If removal fails, the app stays open and reports the failure.
- **Lazy validation:** a 401/403 from any content endpoint (catalog, search or details) raises a screen flag. `AppView` deletes the key according to its backend in the background and returns to onboarding with **The service rejected the key**. The key value is never placed in the notification or logs.
- **Key change:** onboarding accepts a new key; saving overwrites the existing backend record, and the old key is replaced by `SecretStore::set`.

## Threat model

**Protected:** the application keeps the API key out of ordinary files, logs, application error reports and commits and relies on the operating system or file encryption for persistent storage.

**Not protected (honest list):**

- A keylogger or malicious process with the user’s permissions can inspect the running process memory or create a dump; this is a limitation of every client application.
- A compromised system store, such as an unlocked Secret Service, Credential Manager, or Keychain under the attacker’s account.
- For `passphrase_file`, the encryption strength depends entirely on the passphrase; offline guessing is possible if the file is stolen.
- Traffic to the service is protected only by TLS (rustls). The application intentionally does not bypass Cloudflare or content protections.

## Local web access

- In a `local-web` build, the server is enabled manually for the current run.
  It binds to one active interface address and verifies that the TCP client's
  private IPv4 address is in the selected subnet without trusting proxy headers.
  Losing or changing the address stops the server. Traffic can still be
  redirected or tampered with within the network.
- The `local_web_default_address` setting in `settings.toml` stores only the interface's IPv4 address. It does not start the server when the app launches or save invitations or sessions. If the address is unavailable, the app does not switch networks automatically.
- The one-time link contains 256 random bits and is valid for two minutes. The
  browser clears the fragment before exchanging it for a separate session.
  The server keeps sessions and their CSRF tokens in memory. The session cookie
  uses `HttpOnly`, `SameSite=Strict` and `Path=/api/`. Sessions are tied to the
  client's IP and expire after 30 minutes without data requests or 8 hours
  overall. Status checks do not extend the idle lifetime.
- Starting from the tray copies the link to the system clipboard, where it may be recorded in clipboard history. The PC browser's QR page uses a random path on `127.0.0.1`, is not cached, and does not exchange the invitation for a session. An already displayed QR stops granting access once the invitation expires or is revoked.
- Requests require an exact `Host` match. Writes require an exact `Origin`,
  JSON and the session's CSRF token. CORS is disabled; the browser receives
  only allowlisted UI preferences from settings. Paired devices can read and
  change favorite status and read comments for individual galleries through the
  desktop's nhentai account. Comments render as plain text. Responses are
  not cached; the listener keeps no request log and writes no tokens or cookies
  to disk.
- Revoking access closes current HTTP connections and invalidates sessions and
  the link, but cannot remove pages the browser has already shown. HTTP does
  not guarantee confidentiality or integrity: a network observer can intercept
  pairing, content or session data. The API key and proxy password are never
  transmitted on this connection.

## Security tests

- Key leakage: `Debug`/`Display` for API models, API errors (`ApiError`, `SecretsError`), `SecretString` and the authenticated client do not contain the key value; tests search their string representations for a fake key phrase.
- `passphrase_file` in a temporary directory, without touching real XDG directories: encryption/decryption round trip; wrong passphrase → `Decrypt` without technical details; passphrases shorter than eight characters are rejected; file mode 0600; no plaintext key bytes; `delete` removes the file.
- Session storage: set → get → delete.
- API client with wiremock: 200, 401/403, 429 with and without `Retry-After`, timeout, connection failure, malformed JSON, 422 and the single 429 retry (`Retry-After` ≤ 5 seconds succeeds after waiting; longer delays fail without sleeping).
- Lazy validation (stage 6): `MockMangaApi::set_unauthorized` injects 401/403 on content endpoints; `key_rejected` is raised only for `Unauthorized` (covered by a catalog-delegate unit test).
- Tests and fixtures never contain real keys.
- `local-web`: tests for one-time pairing, expiration, session revocation, subnet checks, and requests with Host, Origin and CSRF.
