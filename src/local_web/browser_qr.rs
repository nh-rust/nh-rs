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
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use secrecy::ExposeSecret as _;
use sha2::{Digest as _, Sha256};
use tokio::task::JoinSet;

use super::auth::{Auth, random_token};
use crate::{
    settings::LanguageSetting,
    ui::{i18n, i18n::tr_static, theme::Palette},
};

const PAGE_STYLE: &str = include_str!("web/qr.css");
const LOGO: &[u8] = include_bytes!("../../assets/logo.png");

struct Preview {
    png: Option<Arc<[u8]>>,
    palette: Palette,
}

pub(super) struct BrowserQr {
    host: String,
    path: String,
    preview: Mutex<Preview>,
    auth: Arc<Auth>,
}

impl BrowserQr {
    pub(super) fn bind(auth: Arc<Auth>) -> io::Result<(TcpListener, Arc<Self>)> {
        let socket = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
        socket.set_nonblocking(true)?;
        let qr = Self {
            host: socket.local_addr()?.to_string(),
            path: format!("/qr/{}", random_token()?.expose_secret()),
            preview: Mutex::new(Preview {
                png: None,
                palette: Palette::dark(),
            }),
            auth,
        };
        Ok((socket, Arc::new(qr)))
    }

    pub(super) fn show(&self, png: Arc<[u8]>, palette: Palette) {
        *self.preview.lock().unwrap() = Preview {
            png: Some(png),
            palette,
        };
    }

    pub(super) fn clear(&self) {
        self.preview.lock().unwrap().png = None;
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

fn page_style(palette: Palette) -> String {
    let [background, surface, border, text, muted, accent] = [
        palette.background,
        palette.surface,
        palette.border,
        palette.text,
        palette.text_secondary,
        palette.accent,
    ]
    .map(|color| {
        let rgb = color.to_rgb();
        let [r, g, b] = [rgb.r, rgb.g, rgb.b].map(|v| (v * 255.).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    });
    format!(
        ":root{{--bg:{background};--surface:{surface};--border:{border};--fg:{text};--muted:{muted};--accent:{accent}}}\n{PAGE_STYLE}"
    )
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
    let (png, palette) = {
        let preview = qr.preview.lock().unwrap();
        (preview.png.clone(), preview.palette)
    };
    let invitation = match (qr.auth.status().1, png) {
        (Some(seconds), Some(png)) => format!(
            "<p class=instruction>{}</p><img class=qr width=248 height=248 alt=\"QR\" src=\"data:image/png;base64,{}\"><p class=status>{}</p>",
            tr_static("Отсканируйте QR-код камерой телефона."),
            STANDARD.encode(png),
            crate::ui::i18n::tr_format!(
                "Одноразовая ссылка действует ещё {seconds} с.",
                "One-time link expires in {seconds} s."
            )
        ),
        _ => format!(
            "<p class=status>{}</p>",
            tr_static("Одноразовая ссылка больше не действует.")
        ),
    };
    let title = tr_static("Локальный доступ");
    let warning = tr_static(super::LAN_WARNING);
    let lang = if i18n::current_language() == LanguageSetting::Russian {
        "ru"
    } else {
        "en"
    };
    let style = page_style(palette);
    let logo = STANDARD.encode(LOGO);
    let hash = STANDARD.encode(Sha256::digest(style.as_bytes()));
    let policy = format!(
        "default-src 'none'; style-src 'sha256-{hash}'; img-src data:; frame-ancestors 'none'; base-uri 'none'"
    );
    let html = Html(format!(
        r#"<!doctype html>
<html lang="{lang}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>nh-rs · {title}</title>
  <link rel="icon" type="image/png" href="data:image/png;base64,{logo}">
  <style>{style}</style>
</head>
<body>
  <main>
    <header>
      <p class="brand"><img src="data:image/png;base64,{logo}" width="24" height="24" alt="">nh-rs</p>
      <h1>{title}</h1>
    </header>
    {invitation}
    <aside class="warning">{warning}</aside>
  </main>
</body>
</html>"#
    ));
    (
        [
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_str(&policy).expect("valid style hash"),
            ),
            (
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                HeaderName::from_static("cross-origin-resource-policy"),
                HeaderValue::from_static("same-origin"),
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
        let palette = Palette::selected(crate::settings::ThemeSetting::Midnight);
        qr.show(Arc::from(&b"image-bytes"[..]), palette);
        let url = qr.url();
        assert!(!url.contains(token.expose_secret()));
        let listener = tokio::net::TcpListener::from_std(socket).unwrap();
        let service = tokio::spawn(qr.clone().serve(listener));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let response = client.get(&url).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let policy = response.headers()[header::CONTENT_SECURITY_POLICY].clone();
        let body = response.text().await.unwrap();
        assert!(body.contains("<img class=qr "));
        let logo = STANDARD.encode(LOGO);
        assert!(body.contains(&format!("<img src=\"data:image/png;base64,{logo}\"")));
        let style = body
            .split_once("<style>")
            .unwrap()
            .1
            .split_once("</style>")
            .unwrap()
            .0;
        assert!(style.contains("--bg:#101728;--surface:#1f2a47"));
        let style_hash = STANDARD.encode(Sha256::digest(style.as_bytes()));
        assert!(
            policy
                .to_str()
                .unwrap()
                .contains(&format!("style-src 'sha256-{style_hash}'"))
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
        assert!(!used.text().await.unwrap().contains("<img class=qr "));
        service.abort();
    }
}
