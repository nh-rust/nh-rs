//! Presents the invitation in the PC's browser without serving the QR over the LAN.

use std::{
    io,
    net::TcpListener,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Router,
    extract::State,
    http::{HeaderMap, HeaderName, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use secrecy::ExposeSecret as _;
use tokio::task::JoinSet;

use super::auth::{Auth, random_token};
use crate::ui::i18n::tr_static;

pub(super) struct BrowserQr {
    host: String,
    path: String,
    png: Mutex<Option<Arc<[u8]>>>,
    auth: Arc<Auth>,
}

impl BrowserQr {
    pub(super) fn bind(auth: Arc<Auth>) -> io::Result<(TcpListener, Arc<Self>)> {
        let socket = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
        socket.set_nonblocking(true)?;
        let qr = Self {
            host: socket.local_addr()?.to_string(),
            path: format!("/qr/{}", random_token()?.expose_secret()),
            png: Mutex::default(),
            auth,
        };
        Ok((socket, Arc::new(qr)))
    }

    pub(super) fn set(&self, png: Option<Arc<[u8]>>) {
        *self.png.lock().unwrap() = png;
    }

    pub(super) fn url(&self) -> String {
        format!("http://{}{}", self.host, self.path)
    }

    pub(super) async fn serve(self: Arc<Self>, listener: tokio::net::TcpListener) {
        let router = Router::new().route(&self.path, get(page)).with_state(self);
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                _ = connections.join_next(), if !connections.is_empty() => {}
                socket = listener.accept() => {
                    let Ok((socket, _)) = socket else { break; };
                    if connections.len() >= 8 { continue; }
                    let router = hyper_util::service::TowerToHyperService::new(router.clone());
                    connections.spawn(async move {
                        let _ = tokio::time::timeout(Duration::from_secs(5), hyper::server::conn::http1::Builder::new()
                            .keep_alive(false)
                            .serve_connection(hyper_util::rt::TokioIo::new(socket), router)).await;
                    });
                }
            }
        }
    }
}

async fn page(State(qr): State<Arc<BrowserQr>>, headers: HeaderMap) -> Response {
    if headers.get_all(header::HOST).iter().count() != 1
        || headers
            .get(header::HOST)
            .and_then(|host| host.to_str().ok())
            != Some(qr.host.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let png = qr.png.lock().unwrap().clone();
    let image = match (qr.auth.status().1, png) {
        (Some(seconds), Some(png)) => format!(
            "<img width=300 height=300 alt=QR src=\"data:image/png;base64,{}\"><p>{}</p>",
            STANDARD.encode(png),
            crate::ui::i18n::tr_format!(
                "Одноразовая ссылка действует ещё {seconds} с.",
                "One-time link expires in {seconds} s."
            )
        ),
        _ => format!(
            "<p>{}</p>",
            tr_static("Одноразовая ссылка больше не действует.")
        ),
    };
    let title = tr_static("Локальный доступ");
    let warning = tr_static(super::LAN_WARNING);
    let html = Html(format!(
        "<!doctype html><html><head><meta charset=utf-8><meta name=viewport content=\"width=device-width, initial-scale=1\"><title>nh-rs · {title}</title></head><body><main><h1>nh-rs · {title}</h1><p>{warning}</p>{image}</main></body></html>"
    ));
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; img-src data:; frame-ancestors 'none'; base-uri 'none'",
            ),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                HeaderName::from_static("cross-origin-resource-policy"),
                "same-origin",
            ),
        ],
        html,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn qr_page_is_loopback_only_and_does_not_consume_invitation() {
        let auth = Arc::new(Auth::new());
        let (socket, qr) = BrowserQr::bind(auth.clone()).unwrap();
        assert!(socket.local_addr().unwrap().ip().is_loopback());
        let token = auth.issue_pair().unwrap();
        qr.set(Some(Arc::from(&b"image-bytes"[..])));
        let url = qr.url();
        assert!(!url.contains(token.expose_secret()));
        let listener = tokio::net::TcpListener::from_std(socket).unwrap();
        let service = tokio::spawn(qr.clone().serve(listener));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let response = client.get(&url).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert!(
            response
                .text()
                .await
                .unwrap()
                .contains("data:image/png;base64,")
        );
        let denied = client
            .get(&url)
            .header(header::HOST, "example.test")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert!(
            auth.exchange(token.expose_secret(), "192.168.1.2".parse().unwrap())
                .is_ok()
        );
        let used = client.get(&url).send().await.unwrap();
        assert!(
            !used
                .text()
                .await
                .unwrap()
                .contains("data:image/png;base64,")
        );
        service.abort();
    }
}
