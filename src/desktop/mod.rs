//! Keeps the application state alive while its desktop window is in the tray.

mod autostart;
mod tray;

use std::sync::Arc;

use gpui::*;
use gpui_component::{Root, WindowExt as _, notification::Notification};
use tokio::sync::mpsc;

use crate::{
    AppView,
    offline::Downloads,
    secrets,
    settings::{Settings, TraySettings},
    ui::{
        confirm::confirm_storage,
        i18n::{self, tr, tr_format},
    },
    updates::{self, BuildVariant, Update},
};
use tray::{Action, Event};

pub(crate) const APP_ID: &str = "io.github.skadi_project.nh_rs";
const UPDATE_NOTIFICATION: &str = "nh-rs.update";
type WindowAction = Box<dyn FnOnce(&Entity<AppView>, &mut Window, &mut App)>;

/// Application-level owner of the window, desktop settings, and tray callbacks.
pub(crate) struct Desktop {
    app: Entity<AppView>,
    window: Option<WindowHandle<Root>>,
    opening: Option<Task<()>>,
    window_actions: Vec<WindowAction>,
    bounds: Option<WindowBounds>,
    prefs: TraySettings,
    native: Option<tray::Native>,
    menu: tray::State,
    #[cfg(target_os = "linux")]
    events: mpsc::UnboundedSender<Event>,
    preferences_task: Option<Task<()>>,
    error: Option<&'static str>,
    signing_out: bool,
    checking: bool,
    update: Option<Update>,
}

struct DesktopHandle(Entity<Desktop>);
impl Global for DesktopHandle {}

impl Desktop {
    pub(crate) fn start(settings: &Settings, cx: &mut App) {
        let app = cx.new(AppView::new);
        let (events, mut receiver) = mpsc::unbounded_channel();
        #[cfg(target_os = "windows")]
        tray::connect(events.clone());
        // macOS-бета (M1): событий трея нет — отправитель закрывается сразу,
        // фоновый цикл получения завершается.
        #[cfg(target_os = "macos")]
        drop(events);
        let desktop = cx.new(|cx: &mut Context<Self>| {
            cx.observe(&app, |desktop, _, cx| desktop.refresh_menu(cx))
                .detach();
            let downloads = app.read(cx).downloads.clone();
            cx.observe(&downloads, |desktop, _, cx| desktop.refresh_menu(cx))
                .detach();
            #[cfg(feature = "local-web")]
            {
                let local = app.read(cx).local_access.clone();
                cx.observe(&local, |desktop, local, cx| {
                    desktop.refresh_menu(cx);
                    desktop.present_local_invitation(local, cx);
                })
                .detach();
            }
            cx.spawn(async move |this, cx| {
                while let Some(event) = receiver.recv().await {
                    if this
                        .update(cx, |desktop, cx| desktop.dispatch(event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            Self {
                app: app.clone(),
                window: None,
                opening: None,
                window_actions: Vec::new(),
                bounds: None,
                prefs: settings.tray,
                native: None,
                menu: tray::State::default(),
                #[cfg(target_os = "linux")]
                events,
                preferences_task: None,
                error: None,
                signing_out: false,
                checking: false,
                update: None,
            }
        });
        cx.set_global(DesktopHandle(desktop.clone()));
        let weak = desktop.downgrade();
        cx.on_window_closed({
            let weak = weak.clone();
            move |cx, id| {
                let _ = weak.update(cx, |desktop, cx| {
                    if desktop
                        .window
                        .is_some_and(|window| window.window_id() == id)
                    {
                        desktop.window = None;
                        if desktop.prefs.close_to_tray && !desktop.tray_available() {
                            cx.quit();
                        }
                    }
                });
            }
        })
        .detach();
        cx.on_system_notification_response(move |response, cx| {
            if response.tag.as_ref() == UPDATE_NOTIFICATION {
                let _ = weak.update(cx, |desktop, cx| desktop.open_update(cx));
            }
        });
        desktop.update(cx, |desktop, cx| {
            desktop.show_window(cx);
            if desktop.prefs.enabled {
                desktop.apply_preferences(desktop.prefs, cx);
            }
        });
    }

    pub(crate) fn get(cx: &App) -> Option<Entity<Self>> {
        cx.try_global::<DesktopHandle>()
            .map(|handle| handle.0.clone())
    }

    pub(crate) fn preferences(&self) -> TraySettings {
        self.prefs
    }
    pub(crate) fn busy(&self) -> bool {
        self.preferences_task.is_some()
    }
    pub(crate) fn signing_out(&self) -> bool {
        self.signing_out
    }
    pub(crate) fn settings_error(&self) -> Option<&'static str> {
        self.error
    }

    pub(crate) fn tray_available(&self) -> bool {
        self.prefs.enabled && self.native.as_ref().is_some_and(tray::Native::available)
    }

    pub(crate) fn apply_preferences(&mut self, mut prefs: TraySettings, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        if !prefs.enabled {
            prefs.autostart = false;
        }
        let old = self.prefs;
        self.error = None;
        let menu = self.menu_state(cx);
        let start = prefs.enabled && self.native.is_none();
        // macOS-бета (M1): заглушка трея стартует синхронно, как на Windows.
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        let native = start.then(|| tray::Native::start(menu));
        #[cfg(target_os = "linux")]
        let native = {
            let events = self.events.clone();
            cx.background_executor()
                .spawn(async move { start.then(|| tray::Native::start(menu, events)) })
        };
        self.preferences_task = Some(cx.spawn(async move |this, cx| {
            #[cfg(target_os = "linux")]
            let native = native.await;
            let native = match native.transpose() {
                Ok(native) => native,
                Err(error) => {
                    tracing::warn!(%error, "could not register tray icon");
                    let _ = this.update(cx, |desktop, cx| {
                        desktop.preferences_failed(
                            "Системный трей недоступен в текущем окружении.",
                            cx,
                        )
                    });
                    return;
                }
            };
            if prefs.autostart != old.autostart {
                let result = cx
                    .background_executor()
                    .spawn(async_compat::Compat::new(autostart::set(prefs.autostart)))
                    .await;
                if let Err(error) = result {
                    tracing::warn!(%error, "could not update login startup");
                    let _ = this.update(cx, |desktop, cx| {
                        desktop.preferences_failed("Не удалось изменить автозапуск.", cx)
                    });
                    return;
                }
            }
            let saved = this.update(cx, |desktop, cx| {
                if old != prefs {
                    let mut settings = Settings::load();
                    settings.tray = prefs;
                    if let Err(error) = settings.save() {
                        tracing::warn!(%error, "could not save tray preferences");
                        desktop.error = Some("Не удалось сохранить настройки трея.");
                        return false;
                    }
                }
                desktop.prefs = prefs;
                if !prefs.enabled {
                    desktop.native = None;
                }
                if let Some(native) = native {
                    native.refresh(desktop.menu_state(cx), cx);
                    desktop.native = Some(native);
                }
                true
            });
            if matches!(saved, Ok(false))
                && prefs.autostart != old.autostart
                && let Err(error) = cx
                    .background_executor()
                    .spawn(async_compat::Compat::new(autostart::set(old.autostart)))
                    .await
            {
                tracing::warn!(%error, "could not restore login startup");
            }
            let _ = this.update(cx, |desktop, cx| {
                desktop.preferences_task = None;
                desktop.refresh_menu(cx);
                cx.notify();
            });
        }));
        self.refresh_menu(cx);
        cx.notify();
    }

    fn preferences_failed(&mut self, message: &'static str, cx: &mut Context<Self>) {
        self.error = Some(message);
        self.preferences_task = None;
        self.refresh_menu(cx);
        cx.notify();
    }

    fn menu_state(&self, cx: &App) -> tray::State {
        let app = self.app.read(cx);
        #[cfg(feature = "local-web")]
        let local = app.local_access.read(cx);
        tray::State {
            signed_in: app.account_key.is_some(),
            signing_out: self.signing_out,
            checking: self.checking,
            preferences_busy: self.busy(),
            update_ready: matches!(self.update, Some(Update::Available { .. })),
            storage_busy: app.downloads.read(cx).storage_busy(),
            language: i18n::current_language(),
            dark_icons_background: matches!(
                cx.window_appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
            #[cfg(feature = "local-web")]
            local_running: local.running(),
            #[cfg(feature = "local-web")]
            local_busy: local.busy(),
        }
    }

    fn refresh_menu(&mut self, cx: &mut Context<Self>) {
        let next = self.menu_state(cx);
        if self.menu != next {
            self.menu = next;
            if let Some(native) = &self.native {
                native.refresh(next, cx);
            }
        }
    }

    fn dispatch(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            #[cfg(target_os = "linux")]
            Event::AvailabilityChanged => {
                if self.prefs.enabled && self.window.is_none() && !self.tray_available() {
                    self.show_window(cx);
                }
                cx.notify();
            }
            Event::Action(action) if self.prefs.enabled && !self.signing_out => match action {
                Action::Open => self.show_window(cx),
                #[cfg(feature = "local-web")]
                Action::LocalAccess => self.toggle_local_access(cx),
                Action::ClearCache => self.clear_cache(cx),
                Action::CheckUpdates => self.check_updates(cx),
                Action::OpenUpdate => self.open_update(cx),
                Action::SignOut => self.confirm_sign_out(cx),
                Action::Quit if !self.busy() && !self.app.read(cx).removing_key(cx) => cx.quit(),
                Action::Quit => {}
            },
            Event::Action(_) => {}
        }
    }

    fn show_window(&mut self, cx: &mut Context<Self>) {
        self.with_window(cx, |_, _, _| {});
    }

    fn with_window(
        &mut self,
        cx: &mut Context<Self>,
        action: impl FnOnce(&Entity<AppView>, &mut Window, &mut App) + 'static,
    ) {
        let app = self.app.clone();
        if let Some(window) = self.window {
            if let Err(error) = window.update(cx, |_, window, cx| {
                window.activate_window();
                action(&app, window, cx);
            }) {
                tracing::warn!(%error, "could not activate application window");
            }
            return;
        }
        if self.opening.is_some() {
            self.window_actions.push(Box::new(action));
            return;
        }
        let mut initial = size(px(1340.), px(860.));
        if let Some(display) = cx.primary_display() {
            let available = display.bounds().size;
            initial.width = initial.width.min(available.width * 0.94);
            initial.height = initial.height.min(available.height * 0.9);
        }
        let weak = cx.weak_entity();
        let view = app.clone();
        let bounds = self
            .bounds
            .unwrap_or_else(|| WindowBounds::centered(None, initial, cx));
        let open = cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("nh-rs".into()),
                    ..Default::default()
                }),
                app_id: Some(APP_ID.into()),
                icon: image::load_from_memory(include_bytes!("../../assets/logo.png"))
                    .ok()
                    .map(|icon| Arc::new(icon.to_rgba8())),
                window_bounds: Some(bounds),
                window_min_size: Some(size(px(560.), px(480.))),
                ..Default::default()
            },
            move |window, cx| {
                let appearance = weak.clone();
                window
                    .observe_window_appearance(move |_, cx| {
                        let _ = appearance.update(cx, |desktop, cx| desktop.refresh_menu(cx));
                    })
                    .detach();
                window.on_window_should_close(cx, move |window, cx| {
                    weak.update(cx, |desktop, cx| desktop.should_close(window, cx))
                        .unwrap_or(true)
                });
                cx.new(|cx| Root::new(view, window, cx))
            },
        );
        self.window_actions.push(Box::new(action));
        self.opening = Some(cx.spawn(async move |this, cx| {
            let opened = open.await;
            let _ = this.update(cx, |desktop, cx| {
                desktop.opening = None;
                let actions = std::mem::take(&mut desktop.window_actions);
                match opened {
                    Ok(handle) => {
                        desktop.window = Some(handle);
                        if let Err(error) = handle.update(cx, |_, window, cx| {
                            for action in actions {
                                action(&app, window, cx);
                            }
                        }) {
                            tracing::warn!(%error, "could not act on the restored window");
                        }
                    }
                    Err(error) => {
                        tracing::error!(%error, "could not open application window");
                        if !desktop.tray_available() {
                            cx.quit();
                        }
                    }
                }
            });
        }));
    }

    fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.signing_out || self.busy() || self.app.read(cx).removing_key(cx) {
            return false;
        }
        if self.prefs.close_to_tray && self.tray_available() {
            self.bounds = Some(window.window_bounds());
            cx.set_quit_mode(QuitMode::Explicit);
            // Let the backend finish its native close callback before GPUI drops the window.
            // The desktop still owns the live content entity, so reopening reuses it.
        } else {
            cx.set_quit_mode(QuitMode::LastWindowClosed);
        }
        true
    }

    fn clear_cache(&mut self, cx: &mut Context<Self>) {
        if self.app.read(cx).downloads.read(cx).storage_busy() {
            return;
        }
        self.with_window(cx, |app, window, cx| {
            let downloads = app.update(cx, |app, cx| {
                app.open_settings(cx);
                if let Some(settings) = &app.settings {
                    settings.update(cx, |view, cx| view.show_storage(cx));
                }
                app.downloads.clone()
            });
            Downloads::confirm_clear(&downloads, false, window, cx);
        });
    }

    fn confirm_sign_out(&mut self, cx: &mut Context<Self>) {
        if self.app.read(cx).account_key.is_none() {
            return;
        }
        let desktop = cx.weak_entity();
        self.with_window(cx, move |_, window, cx| {
            confirm_storage(window, cx, "Выйти из текущего аккаунта?",
                tr("Сохранённый API-ключ будет удалён, а nh-rs закроется. При следующем запуске потребуется ввести ключ заново."),
                "Выйти из nh-rs", move |cx| {
                    let _ = desktop.update(cx, |desktop, cx| desktop.sign_out(cx));
                });
        });
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        let app = self.app.read(cx);
        if self.signing_out || app.account_key.is_none() {
            return;
        }
        let backend = app.backend;
        self.signing_out = true;
        self.refresh_menu(cx);
        let work = cx
            .background_executor()
            .spawn(async move { secrets::try_delete_stored_key(backend) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |desktop, cx| {
                if let Err(error) = result {
                    tracing::warn!(%error, "could not sign out from the tray");
                    desktop.signing_out = false;
                    desktop.refresh_menu(cx);
                    desktop.with_window(cx, |_, window, cx| {
                        window.push_notification(
                            Notification::error(tr(
                                "Не удалось удалить API-ключ. Выход не выполнен.",
                            )),
                            cx,
                        );
                    });
                } else {
                    desktop
                        .app
                        .update(cx, |app, cx| app.reset_to_onboarding(None, cx));
                    cx.quit();
                }
            });
        })
        .detach();
    }

    fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.refresh_menu(cx);
        let network = self.app.read(cx).loader.network().clone();
        let work = cx
            .background_executor()
            .spawn(async_compat::Compat::new(updates::check(
                network,
                BuildVariant::INSTALLED,
            )));
        cx.spawn(async move |this, cx| {
            let update = work.await;
            let _ = this.update(cx, |desktop, cx| {
                desktop.checking = false;
                if let Update::Available { version, .. } = &update {
                    cx.show_system_notification(SystemNotification {
                        tag: UPDATE_NOTIFICATION.into(),
                        title: tr("Доступно обновление nh-rs").into(),
                        body: tr_format!(
                            "Доступна версия {version}.",
                            "Version {version} is available."
                        )
                        .into(),
                        actions: vec![SystemNotificationAction {
                            id: "open".into(),
                            label: tr("Открыть nh-rs").into(),
                        }],
                    });
                } else {
                    let message = crate::ui::settings::update_message(&update);
                    if let Some(window) = desktop.window {
                        let _ = window.update(cx, |_, window, cx| {
                            window.push_notification(Notification::info(message), cx);
                        });
                    } else {
                        cx.show_system_notification(SystemNotification {
                            tag: "nh-rs.update-status".into(),
                            title: "nh-rs".into(),
                            body: message.into(),
                            actions: vec![],
                        });
                    }
                }
                desktop.update = Some(update);
                desktop.refresh_menu(cx);
            });
        })
        .detach();
    }

    fn open_update(&mut self, cx: &mut Context<Self>) {
        if self.signing_out {
            return;
        }
        let Some(update) = self.update.clone() else {
            return;
        };
        self.with_window(cx, move |app, _, cx| {
            app.update(cx, |app, cx| {
                app.open_settings(cx);
                if let Some(settings) = &app.settings {
                    settings.update(cx, |view, cx| view.show_update(update, cx));
                }
            });
        });
    }

    #[cfg(feature = "local-web")]
    fn toggle_local_access(&mut self, cx: &mut Context<Self>) {
        let app = self.app.read(cx);
        if app.account_key.is_none() {
            return;
        }
        let local = app.local_access.clone();
        if local.read(cx).busy() {
            return;
        }
        if local.read(cx).running() {
            local.update(cx, |view, cx| view.stop(cx));
            return;
        }
        let hidden = self.window.is_none_or(|handle| {
            handle
                .update(cx, |_, window, _| !window.is_visible())
                .unwrap_or(true)
        });
        local.update(cx, |view, cx| view.start_from_tray(hidden, cx));
        if !hidden {
            self.show_local_settings(cx);
        }
    }

    #[cfg(feature = "local-web")]
    fn show_local_settings(&mut self, cx: &mut Context<Self>) {
        self.with_window(cx, |app, _, cx| {
            app.update(cx, |app, cx| {
                app.open_settings(cx);
                if let Some(settings) = &app.settings {
                    settings.update(cx, |view, cx| view.show_local_access(cx));
                }
            });
        });
    }

    #[cfg(feature = "local-web")]
    fn present_local_invitation(
        &mut self,
        local: Entity<crate::ui::settings::LocalAccess>,
        cx: &mut Context<Self>,
    ) {
        use crate::ui::settings::TrayInvitation;
        let Some(invitation) = local.update(cx, |view, cx| view.take_tray_invitation(cx)) else {
            return;
        };
        let TrayInvitation::Ready { link, browser } = invitation else {
            self.show_local_settings(cx);
            return;
        };
        #[cfg(target_os = "linux")]
        if cx
            .graphical_environment()
            .is_some_and(|env| env.wayland_display.is_some())
        {
            let task = cx.background_executor().spawn(async move {
                let mut copy = wl_clipboard_rs::copy::Options::new();
                copy.sensitive(true);
                copy.copy(
                    wl_clipboard_rs::copy::Source::Bytes(link.into_bytes().into_boxed_slice()),
                    wl_clipboard_rs::copy::MimeType::Text,
                )
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |desktop, cx| {
                    if !local.read(cx).running() { return; }
                        if let Err(error) = result {
                            tracing::warn!(%error, "could not access the Wayland clipboard from the tray");
                            let text = tr("Не удалось скопировать ссылку автоматически. Скопируйте её в разделе «Локальный доступ».");
                            if browser.is_some() {
                                cx.show_system_notification(SystemNotification { tag: "nh-rs.clipboard".into(), title: "nh-rs".into(), body: text.into(), actions: vec![] });
                            } else {
                                desktop.with_window(cx, move |_, window, cx| window.push_notification(Notification::warning(text), cx));
                            }
                        }
                        desktop.show_invitation(browser, cx);
                    });
                }).detach();
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        self.show_invitation(browser, cx);
    }

    #[cfg(feature = "local-web")]
    fn show_invitation(&mut self, browser: Option<String>, cx: &mut Context<Self>) {
        if let Some(url) = browser {
            cx.open_url(&url);
        } else {
            self.show_local_settings(cx);
        }
    }
}
