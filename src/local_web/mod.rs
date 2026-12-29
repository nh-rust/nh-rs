//! Optional, process-local HTTP access to the desktop library.

mod auth;
mod browser_qr;
pub(crate) mod network;
mod routes;
mod server;

pub(crate) use server::Server;

use crate::api::{ApiError, ApiHandle, Pagination, models::Comment};
use crate::settings::{LanguageSetting, ThemeSetting};
use crate::store::HistoryEntry;

/// Warning shared by the desktop control and loopback-only QR view.
pub(crate) const LAN_WARNING: &str = "Используйте только доверенную локальную сеть. HTTP не шифрует страницы и данные сессии: другие участники сети могут их перехватить.";

/// Changes to show on the desktop, and appearance writes that must run on its UI thread.
pub(crate) enum UiEvent {
    Bookmarks,
    History(HistoryEntry),
    Appearance(AppearanceWrite),
    Favorite(FavoriteRequest),
    Comments(CommentsRequest),
}

/// Read one page of gallery comments using the desktop account.
pub(crate) struct CommentsRequest {
    auth: std::sync::Arc<auth::Auth>,
    access: auth::Access,
    id: u64,
    page: u32,
    reply: tokio::sync::oneshot::Sender<Result<Option<Pagination<Comment>>, ApiError>>,
}

impl CommentsRequest {
    pub(crate) async fn run(self, api: ApiHandle, key: Option<secrecy::SecretString>) {
        let Self {
            auth,
            access,
            id,
            page,
            mut reply,
        } = self;
        if reply.is_closed() || !auth.is_authorized(access) {
            return;
        }
        let Some(key) = key else {
            let _ = reply.send(Ok(None));
            return;
        };
        tokio::select! {
            biased;
            _ = reply.closed() => {},
            result = api.comments(&key, id, page) => {
                let _ = reply.send(result.map(Some));
            }
        }
    }
}

/// Account favorite lookup or change, executed on the desktop with its API key.
pub(crate) struct FavoriteRequest {
    auth: std::sync::Arc<auth::Auth>,
    access: auth::Access,
    id: u64,
    saved: Option<bool>,
    reply: tokio::sync::oneshot::Sender<FavoriteResult>,
}

type FavoriteResult = Result<Option<crate::api::models::Favorite>, crate::api::ApiError>;

impl FavoriteRequest {
    /// Send the result of an authorized account request while its browser connection is live.
    pub(crate) async fn run(
        self,
        api: crate::api::ApiHandle,
        key: Option<secrecy::SecretString>,
    ) -> Option<u64> {
        let Self {
            auth,
            access,
            id,
            saved,
            mut reply,
        } = self;
        if reply.is_closed() || !auth.is_authorized(access) {
            return None;
        }
        let Some(key) = key else {
            let _ = reply.send(Ok(None));
            return None;
        };
        let result = tokio::select! {
            biased;
            _ = reply.closed() => return None,
            result = api.favorite(&key, id, saved) => result,
        };
        let changed = saved.is_some() && result.is_ok();
        let _ = reply.send(result.map(Some));
        changed.then_some(id)
    }
}

/// Whitelisted appearance fields; this never deserializes full desktop settings.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Appearance {
    pub(crate) theme: Option<ThemeSetting>,
    pub(crate) language: Option<LanguageSetting>,
}

/// A pending web request that still needs authorization at the time of the write.
pub(crate) struct AppearanceWrite {
    auth: std::sync::Arc<auth::Auth>,
    access: auth::Access,
    change: Appearance,
    reply: tokio::sync::oneshot::Sender<Result<(), auth::Denied>>,
}

impl AppearanceWrite {
    /// Apply the update only while the request is live and authorized.
    pub(crate) fn apply(self, write: impl FnOnce(Appearance) -> std::io::Result<()>) {
        if !self.reply.is_closed() {
            let result = self.auth.commit(self.access, || write(self.change));
            let _ = self.reply.send(result);
        }
    }
}
