//! Native tray menus. Callbacks only send messages; GPUI owns all application state.

// macOS-бета (M1): нативный трей только под Linux/Windows; под macOS
// работает заглушка `platform` без resvg/ksni/tray-icon.
#[cfg(not(target_os = "macos"))]
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};
#[cfg(not(target_os = "macos"))]
use tokio::sync::mpsc::UnboundedSender;

#[cfg(not(target_os = "macos"))]
use crate::ui::i18n::tr_static;

#[derive(Clone, Copy, PartialEq, Eq)]
// macOS-бета (M1): под macOS события трея не конструируются (меню нет) —
// глушим dead_code только под macOS.
#[cfg_attr(target_os = "macos", allow(dead_code))]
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

impl Action {
    #[cfg(not(target_os = "macos"))]
    fn icon(self, size: u32, dark: bool) -> Pixmap {
        let path = match self {
            Self::Open => "M4 5h16v14H4z M4 9h16 M8 7h1",
            #[cfg(feature = "local-web")]
            Self::LocalAccess => {
                "M3 9a14 14 0 0 1 18 0 M6 12a9 9 0 0 1 12 0 M9 15a5 5 0 0 1 6 0 M12 18h.01"
            }
            Self::ClearCache => "M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13 M10 10v7 M14 10v7",
            Self::CheckUpdates => {
                "M19 10a7 7 0 0 0-12-4L4 9 M4 4v5h5 M5 14a7 7 0 0 0 12 4l3-3 M20 20v-5h-5"
            }
            Self::OpenUpdate => "M12 16V4m-5 5 5-5 5 5 M5 16v4h14v-4",
            Self::SignOut => "M10 4H5v16h5 M9 12h11m-4-4 4 4-4 4",
            Self::Quit => "M12 4v7 M7 6a8 8 0 1 0 10 0",
        };
        let (stroke, outline) = if dark {
            ("#dedede", "#303030")
        } else {
            ("#424242", "#d8d8d8")
        };
        // A thin neutral outline also works on panels whose palette differs from the OS.
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><g fill="none" stroke-linecap="round" stroke-linejoin="round"><path stroke="{outline}" stroke-width="3.6" d="{path}"/><path stroke="{stroke}" stroke-width="2" d="{path}"/></g></svg>"#
        );
        let tree =
            usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("valid tray icon SVG");
        let mut pixmap = Pixmap::new(size, size).expect("valid tray icon size");
        let scale = size as f32 / 24.;
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        pixmap
    }
}

// macOS-бета (M1): вариант `Action` под macOS не конструируется —
// глушим dead_code только под macOS.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) enum Event {
    Action(Action),
    #[cfg(target_os = "linux")]
    AvailabilityChanged,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
// macOS-бета (M1): поля состояния строятся, но меню-рендерера нет —
// чтение полей отсутствует, глушим dead_code только под macOS.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(super) struct State {
    pub signed_in: bool,
    pub signing_out: bool,
    pub checking: bool,
    pub update_ready: bool,
    pub preferences_busy: bool,
    pub storage_busy: bool,
    pub language: crate::settings::LanguageSetting,
    pub dark_icons_background: bool,
    #[cfg(feature = "local-web")]
    pub local_running: bool,
    #[cfg(feature = "local-web")]
    pub local_busy: bool,
}

#[cfg(not(target_os = "macos"))]
struct Item {
    action: Action,
    label: &'static str,
    enabled: bool,
}

#[cfg(not(target_os = "macos"))]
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

#[cfg(not(target_os = "macos"))]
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
                        icon_data: action
                            .icon(24, self.state.dark_icons_background)
                            .encode_png()
                            .expect("encode tray menu icon"),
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
        menu::{self, IconMenuItem, Menu, MenuEvent},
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
            let id = match item.action {
                Action::Open => "open",
                #[cfg(feature = "local-web")]
                Action::LocalAccess => "local-access",
                Action::ClearCache => "cache",
                Action::CheckUpdates => "updates",
                Action::OpenUpdate => "open-update",
                Action::SignOut => "sign-out",
                Action::Quit => "quit",
            };
            let pixels = item
                .action
                .icon(16, state.dark_icons_background)
                .take_demultiplied();
            let icon = menu::Icon::from_rgba(pixels, 16, 16).ok();
            if let Err(error) = menu.append(&IconMenuItem::with_id(
                id,
                item.label,
                item.enabled,
                icon,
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

// macOS-бета (M1): нативного трей-стека под macOS нет — заглушка сохраняет
// интерфейс `Native`, чтобы `desktop`-модуль компилировался без ветвлений.
// `available()` всегда false: close-to-tray выключен, закрытие окна
// завершает работу приложения (штатный quit).
#[cfg(target_os = "macos")]
mod platform {
    use super::State;

    pub(in crate::desktop) struct Native;

    impl Native {
        pub(in crate::desktop) fn start(_state: State) -> anyhow::Result<Self> {
            Ok(Self)
        }

        pub(in crate::desktop) fn available(&self) -> bool {
            false
        }

        pub(in crate::desktop) fn refresh(&self, _state: State, _cx: &gpui::App) {}
    }
}

pub(super) use platform::Native;
#[cfg(target_os = "windows")]
pub(super) use platform::connect;
