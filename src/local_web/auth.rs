//! In-memory one-use pairing codes and revocable browser sessions.

use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;
use tokio::sync::watch;
use zeroize::Zeroizing;

const PAIR_LIFETIME: Duration = Duration::from_secs(120);
const IDLE_LIFETIME: Duration = Duration::from_secs(30 * 60);
const MAX_LIFETIME: Duration = Duration::from_secs(8 * 60 * 60);
const ATTEMPT_WINDOW: Duration = Duration::from_secs(10);
const MAX_ATTEMPTS: usize = 16;
const MAX_SESSIONS: usize = 8;

type TokenHash = [u8; 32];

/// Encode independent random bytes with no padding or URL-unsafe characters.
pub(super) fn random_token() -> io::Result<SecretString> {
    let mut bytes = Zeroizing::new([0; 32]);
    getrandom::fill(bytes.as_mut()).map_err(|_| io::Error::other("OS randomness unavailable"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes.as_ref()).into())
}

fn hash(token: &str) -> TokenHash {
    Sha256::digest(token.as_bytes()).into()
}

pub(super) fn valid_token(token: &str) -> bool {
    token.len() == 43
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

struct Pair {
    token: SecretString,
    expires: Instant,
}

struct Session {
    peer: IpAddr,
    csrf: SecretString,
    created: Instant,
    last_use: Instant,
}

impl Session {
    fn alive(&self, now: Instant) -> bool {
        now.duration_since(self.last_use) < IDLE_LIFETIME
            && now.duration_since(self.created) < MAX_LIFETIME
    }
}

#[derive(Default)]
struct State {
    pair: Option<Pair>,
    sessions: HashMap<TokenHash, Session>,
    attempts: Vec<Instant>,
    stopped: bool,
}

/// Credentials provided by a single authenticated request.
#[derive(Clone, Copy)]
pub(super) struct Access {
    session: TokenHash,
    peer: IpAddr,
}

#[derive(Clone, Copy)]
pub(super) enum Denied {
    Invalid,
    Forbidden,
    Busy,
    Unavailable,
}

/// Authorization state for one listener. Its generation cancels work on revocation.
pub(super) struct Auth {
    state: Mutex<State>,
    changed: watch::Sender<()>,
}

impl Auth {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::default(),
            changed: watch::Sender::new(()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|err| err.into_inner())
    }

    pub(super) fn watch(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    pub(super) fn issue_pair(&self) -> io::Result<SecretString> {
        let token = random_token()?;
        let mut state = self.lock();
        if state.stopped {
            return Err(io::Error::other("listener stopped"));
        }
        state.pair = Some(Pair {
            token: token.clone(),
            expires: Instant::now() + PAIR_LIFETIME,
        });
        state.attempts.clear();
        Ok(token)
    }

    pub(super) fn status(&self) -> (bool, Option<u64>, usize) {
        let mut state = self.lock();
        let now = Instant::now();
        state.sessions.retain(|_, session| session.alive(now));
        if state.pair.as_ref().is_some_and(|pair| pair.expires <= now) {
            state.pair = None;
        }
        let remaining = state.pair.as_ref().map(|pair| {
            u64::try_from((pair.expires - now).as_millis().div_ceil(1000)).unwrap_or(120)
        });
        (!state.stopped, remaining, state.sessions.len())
    }

    pub(super) fn revoke(&self, stop: bool) {
        let mut state = self.lock();
        state.pair = None;
        state.sessions.clear();
        state.stopped |= stop;
        self.changed.send_replace(());
    }

    pub(super) fn exchange(&self, token: &str, peer: IpAddr) -> Result<SecretString, Denied> {
        let mut state = self.lock();
        let now = Instant::now();
        if state.stopped {
            return Err(Denied::Invalid);
        }
        state
            .attempts
            .retain(|attempt| now.duration_since(*attempt) < ATTEMPT_WINDOW);
        if state.attempts.len() >= MAX_ATTEMPTS {
            return Err(Denied::Busy);
        }
        state.attempts.push(now);
        let matches = state.pair.as_ref().is_some_and(|pair| {
            pair.expires > now
                && valid_token(token)
                && bool::from(
                    pair.token
                        .expose_secret()
                        .as_bytes()
                        .ct_eq(token.as_bytes()),
                )
        });
        if !matches {
            return Err(Denied::Invalid);
        }
        state.sessions.retain(|_, session| session.alive(now));
        if state.sessions.len() >= MAX_SESSIONS {
            return Err(Denied::Busy);
        }
        let token = random_token().map_err(|_| Denied::Unavailable)?;
        let csrf = random_token().map_err(|_| Denied::Unavailable)?;
        state.pair = None;
        state.sessions.insert(
            hash(token.expose_secret()),
            Session {
                peer,
                csrf,
                created: now,
                last_use: now,
            },
        );
        Ok(token)
    }

    pub(super) fn authorize(
        &self,
        token: &str,
        peer: IpAddr,
        csrf: Option<&str>,
        touch: bool,
    ) -> Result<Access, Denied> {
        if !valid_token(token) {
            return Err(Denied::Invalid);
        }
        let access = Access {
            session: hash(token),
            peer,
        };
        let mut state = self.lock();
        let now = Instant::now();
        let session = state
            .sessions
            .get_mut(&access.session)
            .filter(|session| session.peer == peer && session.alive(now))
            .ok_or(Denied::Invalid)?;
        if let Some(csrf) = csrf
            && (!valid_token(csrf)
                || !bool::from(
                    session
                        .csrf
                        .expose_secret()
                        .as_bytes()
                        .ct_eq(csrf.as_bytes()),
                ))
        {
            return Err(Denied::Forbidden);
        }
        if touch {
            session.last_use = now;
        }
        Ok(access)
    }

    pub(super) fn csrf(&self, access: Access) -> Result<SecretString, Denied> {
        self.with_access(access, |session| session.csrf.clone())
    }

    pub(super) fn is_authorized(&self, access: Access) -> bool {
        self.with_access(access, |_| ()).is_ok()
    }

    /// Serialize a local write with revocation; a queued write must still have access at commit.
    pub(super) fn commit<T>(
        &self,
        access: Access,
        write: impl FnOnce() -> io::Result<T>,
    ) -> Result<T, Denied> {
        self.with_access(access, |_| write())?
            .map_err(|_| Denied::Unavailable)
    }

    fn with_access<T>(
        &self,
        access: Access,
        action: impl FnOnce(&Session) -> T,
    ) -> Result<T, Denied> {
        let state = self.lock();
        let session = state
            .sessions
            .get(&access.session)
            .filter(|session| session.peer == access.peer && session.alive(Instant::now()))
            .ok_or(Denied::Invalid)?;
        Ok(action(session))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_is_consumed_atomically_and_revocation_invalidates_access() {
        let peer = "192.168.1.10".parse().unwrap();
        let auth = Auth::new();
        let pair = auth.issue_pair().unwrap();
        let results = std::thread::scope(|scope| {
            let first = scope.spawn(|| auth.exchange(pair.expose_secret(), peer));
            let second = scope.spawn(|| auth.exchange(pair.expose_secret(), peer));
            [first.join().unwrap(), second.join().unwrap()]
        });
        let mut sessions = results.into_iter().filter_map(Result::ok);
        let token = sessions.next().unwrap();
        assert!(sessions.next().is_none());
        assert_ne!(token.expose_secret(), pair.expose_secret());
        let access = auth
            .authorize(token.expose_secret(), peer, None, true)
            .ok()
            .unwrap();
        assert!(
            auth.authorize(token.expose_secret(), peer, Some("bogus"), true)
                .is_err()
        );
        assert!(
            auth.authorize(
                token.expose_secret(),
                "192.168.1.11".parse().unwrap(),
                None,
                true
            )
            .is_err()
        );
        auth.revoke(false);
        assert!(auth.commit(access, || Ok(())).is_err());
        assert!(auth.csrf(access).is_err());
        auth.revoke(true);
        assert!(auth.issue_pair().is_err());
    }

    #[test]
    fn expiration_and_rotation_cannot_restore_old_credentials() {
        let peer = "192.168.1.10".parse().unwrap();
        let auth = Auth::new();
        let expired = auth.issue_pair().unwrap();
        auth.lock().pair.as_mut().unwrap().expires = Instant::now();
        assert!(auth.exchange(expired.expose_secret(), peer).is_err());
        let previous = auth.issue_pair().unwrap();
        let current = auth.issue_pair().unwrap();
        assert!(auth.exchange(previous.expose_secret(), peer).is_err());
        let token = auth.exchange(current.expose_secret(), peer).ok().unwrap();
        let token = token.expose_secret();
        let now = Instant::now();
        for (created, last_use) in [
            (now - IDLE_LIFETIME, now - IDLE_LIFETIME),
            (now - MAX_LIFETIME, now),
        ] {
            let mut state = auth.lock();
            let session = state.sessions.get_mut(&hash(token)).unwrap();
            session.created = created;
            session.last_use = last_use;
            drop(state);
            assert!(auth.authorize(token, peer, None, true).is_err());
        }
    }
}
