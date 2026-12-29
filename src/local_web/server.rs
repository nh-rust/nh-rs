//! A short-lived listener and its connections, owned by the desktop app.

use std::io;
use std::io::Cursor;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use gpui::RenderImage;
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use secrecy::ExposeSecret;
use tokio::{
    runtime::Builder,
    sync::{mpsc, oneshot},
    task::JoinSet,
};

use super::{
    UiEvent,
    auth::Auth,
    browser_qr::BrowserQr,
    network::{self, Lan},
    routes::{self, Web},
};
use crate::{api::ApiHandle, images::ImageLoaderHandle, ui::theme::Palette};

const MAX_CONNECTIONS: usize = 32;

/// The QR and full manual link share the same single-use credential.
pub(crate) struct Invitation {
    pub(crate) link: secrecy::SecretString,
    pub(crate) qr: Arc<RenderImage>,
    png: Arc<[u8]>,
}

/// Dropping the listener owner immediately revokes access and signals shutdown.
pub(crate) struct Server {
    origin: String,
    auth: Arc<Auth>,
    shutdown: Option<oneshot::Sender<()>>,
    browser: Option<Arc<BrowserQr>>,
    pub(crate) invitation: Option<Invitation>,
}

impl Server {
    /// Bind a random port on the chosen interface and start a dedicated HTTP runtime.
    pub(crate) fn start(
        lan: Lan,
        api: ApiHandle,
        loader: ImageLoaderHandle,
        ui: mpsc::Sender<UiEvent>,
    ) -> io::Result<Self> {
        if !network::interfaces()?.contains(&lan) {
            return Err(io::Error::other("LAN address changed"));
        }
        let socket = TcpListener::bind((lan.address, 0))?;
        socket.set_nonblocking(true)?;
        let host = socket.local_addr()?.to_string();
        let origin = format!("http://{host}");
        let runtime = Builder::new_current_thread().enable_all().build()?;
        let listener = {
            let _runtime = runtime.enter();
            tokio::net::TcpListener::from_std(socket)?
        };
        let (shutdown, stopped) = oneshot::channel();
        let web = Arc::new(Web::new(host, origin.clone(), api, loader, ui));
        let browser = BrowserQr::bind(web.auth.clone())
            .ok()
            .and_then(|(socket, qr)| {
                let _runtime = runtime.enter();
                tokio::net::TcpListener::from_std(socket)
                    .ok()
                    .map(|listener| (listener, qr))
            });
        let mut server = Self {
            origin,
            auth: web.auth.clone(),
            shutdown: Some(shutdown),
            browser: browser.as_ref().map(|(_, qr)| qr.clone()),
            invitation: None,
        };
        server.renew_invitation()?;
        std::thread::Builder::new()
            .name("nh-rs-local-web".into())
            .spawn(move || {
                runtime.block_on(async move {
                    let qr = browser.map(|(listener, qr)| tokio::spawn(qr.serve(listener)));
                    serve(listener, lan, web, stopped).await;
                    if let Some(qr) = qr {
                        qr.abort();
                    }
                });
                runtime.shutdown_background();
            })?;
        Ok(server)
    }

    /// Base browser address, without credentials.
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }

    /// Show the current QR in the PC's browser, without using up the invitation.
    pub(crate) fn browser_qr(&self, palette: Palette) -> Option<String> {
        let browser = self.browser.as_ref()?;
        browser.show(self.invitation.as_ref()?.png.clone(), palette);
        Some(browser.url())
    }

    /// Invalidate the previous invitation and create a new two-minute QR.
    pub(crate) fn renew_invitation(&mut self) -> io::Result<()> {
        if let Some(browser) = &self.browser {
            browser.clear();
        }
        let token = self.auth.issue_pair()?;
        let link = format!("{}/#{}", self.origin, token.expose_secret());
        let code = qrcode::QrCode::new(&link).map_err(|_| io::Error::other("cannot create QR"))?;
        let width = code.width();
        let size = ((width + 8) * 5) as u32;
        let mut pixels = image::RgbaImage::from_pixel(size, size, image::Rgba([255; 4]));
        for y in 0..width {
            for x in 0..width {
                if code[(x, y)] == qrcode::Color::Dark {
                    for dy in 0..5 {
                        for dx in 0..5 {
                            pixels.put_pixel(
                                ((x + 4) * 5 + dx) as u32,
                                ((y + 4) * 5 + dy) as u32,
                                image::Rgba([0, 0, 0, 255]),
                            );
                        }
                    }
                }
            }
        }
        let mut png = Cursor::new(Vec::new());
        pixels
            .write_to(&mut png, image::ImageFormat::Png)
            .map_err(io::Error::other)?;
        self.invitation = Some(Invitation {
            link: link.into(),
            qr: Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
            png: png.into_inner().into(),
        });
        Ok(())
    }

    /// Report listener health, invitation time remaining and number of active sessions.
    pub(crate) fn status(&mut self) -> (bool, Option<u64>, usize) {
        let status = self.auth.status();
        if status.1.is_none() {
            self.invitation = None;
            if let Some(browser) = &self.browser {
                browser.clear();
            }
        }
        status
    }

    /// Revoke all credentials and close outstanding connections without stopping the listener.
    pub(crate) fn revoke_all(&mut self) {
        self.auth.revoke(false);
        if let Some(browser) = &self.browser {
            browser.clear();
        }
        self.invitation = None;
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.auth.revoke(true);
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
    }
}

async fn serve(
    listener: tokio::net::TcpListener,
    lan: Lan,
    web: Arc<Web>,
    mut stopped: oneshot::Receiver<()>,
) {
    let router = routes::router(web.clone());
    let mut connections = JoinSet::new();
    let mut check_interface = tokio::time::interval(Duration::from_secs(5));
    loop {
        tokio::select! {
            _ = &mut stopped => break,
            _ = check_interface.tick() => {
                if !network::interfaces().is_ok_and(|interfaces| interfaces.contains(&lan)) {
                    break;
                }
            }
            _ = connections.join_next(), if !connections.is_empty() => {}
            result = listener.accept() => {
                let Ok((socket, peer)) = result else { break };
                if !lan.allows(peer.ip()) || connections.len() >= MAX_CONNECTIONS {
                    continue;
                }
                let mut revoked = web.auth.watch();
                let router = TowerToHyperService::new(router.clone());
                connections.spawn(async move {
                    let service = hyper::service::service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                        let router = router.clone();
                        let mut req = req.map(axum::body::Body::new);
                        req.extensions_mut().insert(peer.ip());
                        async move { hyper::service::Service::call(&router, req).await }
                    });
                    let mut builder = http1::Builder::new();
                    builder.timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(5))
                        .max_buf_size(16 * 1024);
                    tokio::select! {
                        biased;
                        _ = revoked.changed() => {}
                        _ = tokio::time::sleep(Duration::from_secs(90)) => {}
                        _ = builder.serve_connection(TokioIo::new(socket), service) => {}
                    }
                });
            }
        }
    }
    web.auth.revoke(true);
    connections.shutdown().await;
}
