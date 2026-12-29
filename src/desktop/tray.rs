//! Native tray menus. Callbacks only send messages; GPUI owns all application state.

use tokio::sync::mpsc::UnboundedSender;

use crate::ui::i18n::tr_static;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Open,
    #[cfg(feature = "local-web")]
    LocalAccess,
    ClearCache,
    CheckUpdates,
    OpenUpdate,
    SignOut,
    Quit,
}

pub(super) enum Event {
    Action(Action),
    #[cfg(target_os = "linux")]
    AvailabilityChanged,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct State {
    pub signed_in: bool,
    pub signing_out: bool,
    pub checking: bool,
    pub update_ready: bool,
    pub preferences_busy: bool,
    pub storage_busy: bool,
    pub language: crate::settings::LanguageSetting,
    #[cfg(feature = "local-web")]
    pub local_running: bool,
    #[cfg(feature = "local-web")]
    pub local_busy: bool,
}

struct Item {
    action: Action,
    label: &'static str,
    enabled: bool,
}

impl State {
    fn menu(self) -> Vec<Item> {
        let item = |action, label, enabled| Item {
            action,
            label: tr_static(label),
            enabled,
        };
        vec![
            item(Action::Open, "Открыть nh-rs", true),
            #[cfg(feature = "local-web")]
            item(
                Action::LocalAccess,
                if self.local_running {
                    "Выключить локальный доступ"
                } else {
                    "Включить локальный доступ"
                },
                self.signed_in && !self.signing_out && !self.local_busy,
            ),
            item(
                Action::ClearCache,
                "Очистить кэш",
                !self.storage_busy && !self.signing_out,
            ),
            item(
                Action::CheckUpdates,
                "Проверить обновления",
                !self.checking && !self.signing_out,
            ),
            item(
                Action::OpenUpdate,
                "Доступно обновление nh-rs",
                self.update_ready && !self.signing_out,
            ),
            item(
                Action::SignOut,
                "Выйти из nh-rs",
                self.signed_in && !self.signing_out,
            ),
            item(
                Action::Quit,
                "Закрыть nh-rs",
                !self.signing_out && !self.preferences_busy,
            ),
        ]
        .into_iter()
        .filter(|item| item.action != Action::OpenUpdate || self.update_ready)
        .collect()
    }
}

fn logo() -> image::RgbaImage {
    image::load_from_memory(include_bytes!("../../assets/logo.png"))
        .expect("bundled application icon is PNG")
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8()
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use ksni::{Icon, Tray, blocking::TrayMethods as _, menu::StandardItem};
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    };

    pub(super) struct Model {
        state: State,
        events: UnboundedSender<Event>,
        available: Arc<AtomicBool>,
        icon: Icon,
    }

    impl Tray for Model {
        fn id(&self) -> String {
            super::super::APP_ID.into()
        }
        fn title(&self) -> String {
            "nh-rs".into()
        }
        fn icon_pixmap(&self) -> Vec<Icon> {
            vec![self.icon.clone()]
        }

        fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
            let _ = self.events.send(Event::Action(Action::Open));
        }

        fn tray_unavailable(&self, _: ksni::Error) -> bool {
            self.available.store(false, Ordering::Relaxed);
            self.events.send(Event::AvailabilityChanged).is_ok()
        }

        fn tray_available(&self) {
            self.available.store(true, Ordering::Relaxed);
            let _ = self.events.send(Event::AvailabilityChanged);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            self.state
                .menu()
                .into_iter()
                .map(|item| {
                    let action = item.action;
                    StandardItem {
                        label: item.label.into(),
                        enabled: item.enabled,
                        icon_name: match action {
                            Action::Open => "window-new",
                            #[cfg(feature = "local-web")]
                            Action::LocalAccess => {
                                if self.state.local_running {
                                    "network-offline"
                                } else {
                                    "network-workgroup"
                                }
                            }
                            Action::ClearCache => "edit-clear",
                            Action::CheckUpdates | Action::OpenUpdate => "system-software-update",
                            Action::SignOut => "system-log-out",
                            Action::Quit => "application-exit",
                        }
                        .into(),
                        activate: Box::new(move |tray: &mut Self, _| {
                            let _ = tray.events.send(Event::Action(action));
                        }),
                        ..Default::default()
                    }
                    .into()
                })
                .collect()
        }
    }

    pub(in crate::desktop) struct Native {
        handle: ksni::blocking::Handle<Model>,
        available: Arc<AtomicBool>,
        state: Arc<Mutex<State>>,
    }

    impl Native {
        pub(in crate::desktop) fn start(
            state: State,
            events: UnboundedSender<Event>,
        ) -> anyhow::Result<Self> {
            let available = Arc::new(AtomicBool::new(true));
            let mut pixels = logo().into_raw();
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.rotate_right(1);
            }
            let handle = Model {
                state,
                events,
                available: available.clone(),
                icon: Icon {
                    width: 32,
                    height: 32,
                    data: pixels,
                },
            }
            .disable_dbus_name(true)
            .assume_sni_available(true)
            .spawn()?;
            Ok(Self {
                handle,
                available,
                state: Arc::new(Mutex::new(state)),
            })
        }

        pub(in crate::desktop) fn available(&self) -> bool {
            !self.handle.is_stopped() && self.available.load(Ordering::Relaxed)
        }

        pub(in crate::desktop) fn refresh(&self, state: State, cx: &gpui::App) {
            *self.state.lock().unwrap() = state;
            let state = self.state.clone();
            let handle = self.handle.clone();
            cx.background_executor()
                .spawn(async move {
                    handle.update(|tray| tray.state = *state.lock().unwrap());
                })
                .detach();
        }
    }

    impl Drop for Native {
        fn drop(&mut self) {
            self.handle.shutdown();
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
        menu::{IconMenuItem, Menu, MenuEvent, NativeIcon},
    };

    const ID: &str = "nh-rs-tray";

    pub(in crate::desktop) fn connect(events: UnboundedSender<Event>) {
        let clicks = events.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(event, TrayIconEvent::Click { id, button: MouseButton::Left, button_state: MouseButtonState::Up, .. } if id.as_ref() == ID)
            {
                let _ = clicks.send(Event::Action(Action::Open));
            }
        }));
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let action = match event.id.as_ref() {
                "open" => Action::Open,
                #[cfg(feature = "local-web")]
                "local-access" => Action::LocalAccess,
                "cache" => Action::ClearCache,
                "updates" => Action::CheckUpdates,
                "open-update" => Action::OpenUpdate,
                "sign-out" => Action::SignOut,
                "quit" => Action::Quit,
                _ => return,
            };
            let _ = events.send(Event::Action(action));
        })));
    }

    fn menu(state: State) -> Menu {
        let menu = Menu::new();
        for item in state.menu() {
            let (id, icon) = match item.action {
                Action::Open => ("open", NativeIcon::Computer),
                #[cfg(feature = "local-web")]
                Action::LocalAccess => ("local-access", NativeIcon::Network),
                Action::ClearCache => ("cache", NativeIcon::TrashEmpty),
                Action::CheckUpdates => ("updates", NativeIcon::Info),
                Action::OpenUpdate => ("open-update", NativeIcon::Info),
                Action::SignOut => ("sign-out", NativeIcon::LockUnlocked),
                Action::Quit => ("quit", NativeIcon::Remove),
            };
            if let Err(error) = menu.append(&IconMenuItem::with_id_and_native_icon(
                id,
                item.label,
                item.enabled,
                Some(icon),
                None,
            )) {
                tracing::warn!(%error, "could not add tray menu item");
            }
        }
        menu
    }

    pub(in crate::desktop) struct Native(TrayIcon);

    impl Native {
        pub(in crate::desktop) fn start(state: State) -> anyhow::Result<Self> {
            let icon = Icon::from_rgba(logo().into_raw(), 32, 32)?;
            Ok(Self(
                TrayIconBuilder::new()
                    .with_id(ID)
                    .with_icon(icon)
                    .with_tooltip("nh-rs")
                    .with_menu_on_left_click(false)
                    .with_menu(Box::new(menu(state)))
                    .build()?,
            ))
        }

        pub(in crate::desktop) fn available(&self) -> bool {
            true
        }

        pub(in crate::desktop) fn refresh(&self, state: State, _: &gpui::App) {
            self.0.set_menu(Some(Box::new(menu(state))));
        }
    }
}

pub(super) use platform::Native;
#[cfg(target_os = "windows")]
pub(super) use platform::connect;
