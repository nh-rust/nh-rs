//! Optional, process-local HTTP access to the desktop library.

mod auth;
pub(crate) mod network;
mod routes;
mod server;

pub(crate) use server::Server;

use crate::settings::{LanguageSetting, ThemeSetting};
use crate::store::HistoryEntry;

/// Changes to show on the desktop, and appearance writes that must run on its UI thread.
pub(crate) enum UiEvent {
    Bookmarks,
    History(HistoryEntry),
    Appearance(AppearanceWrite),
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
