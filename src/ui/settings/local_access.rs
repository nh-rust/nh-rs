//! Desktop control for the optional local HTTP listener.

use gpui::prelude::*;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, h_flex, v_flex};
use secrecy::ExposeSecret;
use std::time::Duration;
use tokio::sync::mpsc;

use crate::{
    api::ApiHandle,
    images::ImageLoaderHandle,
    local_web::{
        Server, UiEvent,
        network::{self, Lan},
    },
    ui::{
        i18n::{tr_format, tr_static},
        theme::current_palette,
    },
};

/// The application's listener and the state shown in Settings.
pub(crate) struct LocalAccess {
    api: ApiHandle,
    loader: ImageLoaderHandle,
    ui: mpsc::Sender<UiEvent>,
    server: Option<Server>,
    tray_invitation: Option<bool>,
    interfaces: Vec<Lan>,
    selected_interface: Option<Lan>,
    error: Option<&'static str>,
    task: Option<Task<()>>,
    clock: Option<Task<()>>,
    seconds: Option<u64>,
    sessions: usize,
}

/// A tray start either needs user input or has an invitation ready to present.
pub(crate) enum TrayInvitation {
    Settings,
    Ready {
        link: String,
        browser: Option<String>,
    },
}

impl LocalAccess {
    pub(crate) fn new(
        api: ApiHandle,
        loader: ImageLoaderHandle,
        ui: mpsc::Sender<UiEvent>,
    ) -> Self {
        Self {
            api,
            loader,
            ui,
            server: None,
            tray_invitation: None,
            interfaces: vec![],
            selected_interface: None,
            error: None,
            task: None,
            clock: None,
            seconds: None,
            sessions: 0,
        }
    }

    pub(crate) fn stop(&mut self, cx: &mut Context<Self>) {
        self.server = None;
        self.tray_invitation = None;
        self.task = None;
        self.clock = None;
        self.interfaces.clear();
        self.error = None;
        cx.notify();
    }

    pub(crate) fn running(&self) -> bool {
        self.server.is_some()
    }
    pub(crate) fn busy(&self) -> bool {
        self.task.is_some()
    }

    /// Start from the tray. If an interface must be chosen, Settings finishes the start.
    pub(crate) fn start_from_tray(&mut self, browser: bool, cx: &mut Context<Self>) {
        self.tray_invitation = Some(browser);
        self.detect(cx);
    }

    /// Deliver once; requiring an interface or reporting a failure needs an application window.
    pub(crate) fn take_tray_invitation(&mut self) -> Option<TrayInvitation> {
        if self.busy() {
            return None;
        }
        let browser = self.tray_invitation?;
        if !self.interfaces.is_empty() && self.server.is_none() && self.error.is_none() {
            self.tray_invitation = Some(false);
            return browser.then_some(TrayInvitation::Settings);
        }
        self.tray_invitation = None;
        let Some(server) = &self.server else {
            return Some(TrayInvitation::Settings);
        };
        let Some(invite) = &server.invitation else {
            return Some(TrayInvitation::Settings);
        };
        let link = invite.link.expose_secret().to_owned();
        let browser = if browser { server.browser_qr() } else { None };
        Some(TrayInvitation::Ready { link, browser })
    }

    fn detect(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.interfaces.clear();
        let scan = cx
            .background_executor()
            .spawn(async { network::interfaces() });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = scan.await;
            let _ = this.update(cx, |view, cx| {
                view.task = None;
                match result.as_deref() {
                    Ok([only]) => view.start(*only, cx),
                    Ok([]) => view.error = Some("Не найден подходящий частный IPv4-адрес."),
                    Ok(addresses)
                        if view.tray_invitation.is_some()
                            && let Some(lan) = view.selected_interface
                            && addresses.contains(&lan) =>
                    {
                        view.start(lan, cx);
                    }
                    Ok(addresses) => view.interfaces = addresses.to_vec(),
                    Err(_) => view.error = Some("Не удалось определить локальные адреса."),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn start(&mut self, lan: Lan, cx: &mut Context<Self>) {
        let (api, loader, ui) = (self.api.clone(), self.loader.clone(), self.ui.clone());
        let start = cx
            .background_executor()
            .spawn(async move { Server::start(lan, api, loader, ui) });
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = start.await;
            let _ = this.update(cx, |view, cx| {
                view.task = None;
                match result {
                    Ok(server) => {
                        view.interfaces.clear();
                        view.selected_interface = Some(lan);
                        view.server = Some(server);
                        view.update_status(cx);
                        let executor = cx.background_executor().clone();
                        view.clock = Some(cx.spawn(async move |this, cx| {
                            loop {
                                executor.timer(Duration::from_secs(1)).await;
                                if !this
                                    .update(cx, |view, cx| view.update_status(cx))
                                    .unwrap_or(false)
                                {
                                    break;
                                }
                            }
                        }));
                    }
                    Err(_) => view.error = Some("Не удалось запустить локальный сервер."),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn update_status(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(server) = &mut self.server else {
            return false;
        };
        let (running, seconds, sessions) = server.status();
        if !running {
            self.server = None;
            self.error = Some("Локальный сервер остановился. Проверьте подключение к сети.");
            cx.notify();
            return false;
        }
        if (self.seconds, self.sessions) != (seconds, sessions) {
            self.seconds = seconds;
            self.sessions = sessions;
            cx.notify();
        }
        true
    }
}

impl Render for LocalAccess {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = current_palette(cx);
        let warning = tr_static(crate::local_web::LAN_WARNING);
        let content = v_flex()
            .w_full()
            .items_start()
            .gap_3()
            .child(div().text_color(palette.text_secondary).child(warning))
            .children(
                self.error
                    .map(|text| div().text_color(palette.error).child(tr_static(text))),
            );
        if let Some(server) = &self.server {
            let count = self.sessions;
            return content
                .child(div().child(server.origin().to_owned()))
                .child(tr_format!(
                    "Активных подключений: {count}",
                    "Active sessions: {count}"
                ))
                .children(server.invitation.as_ref().map(|invite| {
                    let seconds = self.seconds.unwrap_or(0);
                    v_flex()
                        .w_full()
                        .items_start()
                        .gap_2()
                        .child(
                            img(invite.qr.clone())
                                .size(px(230.))
                                .max_w_full()
                                .object_fit(ObjectFit::Contain),
                        )
                        .child(tr_format!(
                            "Одноразовая ссылка действует ещё {seconds} с.",
                            "One-time link expires in {seconds} s."
                        ))
                        .child(
                            div()
                                .w_full()
                                .text_sm()
                                .truncate()
                                .child(invite.link.expose_secret().to_owned()),
                        )
                        .child(
                            Button::new("copy-lan-link")
                                .label(tr_static("Копировать одноразовую ссылку"))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.update_status(cx);
                                    if let Some(invite) = view
                                        .server
                                        .as_ref()
                                        .and_then(|server| server.invitation.as_ref())
                                    {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            invite.link.expose_secret().to_owned(),
                                        ));
                                    }
                                })),
                        )
                }))
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("renew-lan-qr")
                                .label(tr_static("Новая ссылка и QR-код"))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.error = view
                                        .server
                                        .as_mut()
                                        .and_then(|server| server.renew_invitation().err())
                                        .map(|_| "Не удалось создать одноразовую ссылку.");
                                    view.update_status(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("revoke-lan-sessions")
                                .label(tr_static("Отключить все устройства"))
                                .on_click(cx.listener(|view, _, _, cx| {
                                    if let Some(server) = &mut view.server {
                                        server.revoke_all();
                                    }
                                    view.update_status(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("stop-lan")
                                .label(tr_static("Выключить локальный доступ"))
                                .on_click(cx.listener(|view, _, _, cx| view.stop(cx))),
                        ),
                );
        }
        let busy = self.task.is_some();
        content
            .child(
                Button::new("start-lan")
                    .primary()
                    .disabled(busy)
                    .label(tr_static(if busy {
                        "Проверка локальной сети…"
                    } else {
                        "Включить локальный доступ"
                    }))
                    .on_click(cx.listener(|view, _, _, cx| view.detect(cx))),
            )
            .when(!self.interfaces.is_empty(), |content| {
                content
                    .child(tr_static(
                        "Выберите адрес сети, к которой подключён телефон.",
                    ))
                    .children(self.interfaces.iter().copied().map(|lan| {
                        Button::new(SharedString::from(lan.address.to_string()))
                            .disabled(busy)
                            .label(format!("{}/{}", lan.address, lan.prefix()))
                            .on_click(cx.listener(move |view, _, _, cx| view.start(lan, cx)))
                    }))
            })
    }
}
