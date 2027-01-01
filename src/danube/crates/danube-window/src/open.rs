//! Opening the window and keeping it on the desktop theme.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender};
use gpui::{
    px, size, App, AppContext as _, Bounds, Context, Task, TitlebarOptions, Window, WindowBounds,
    WindowHandle, WindowOptions,
};
use losos_words::t;
use mcsapi_components_gpui::{bind_text_input_keys, install_theme, Assets, HanFonts, TextInput};
use mcsapi_theme::HanShapes;

use super::page::PageInput;
use super::state::State;
use super::theme::ThemeWatch;
use super::BrowserWindow;
use crate::derisk::{self, Update};
use danube_shared::{Command, Commands, Event};

/// What the window is joined to `WebKit` and derisk by.
pub struct Wiring {
    pub commands: Commands,
    pub events: Receiver<Event>,
    /// What `WebKit`'s thread wakes the window with after each event.
    pub woken: async_channel::Receiver<()>,
    pub updates: Sender<Update>,
    /// A captive portal's sign-in window: one page, no tabs.
    pub captive: bool,
}

impl Wiring {
    /// Runs the window until it closes.
    ///
    /// # Errors
    ///
    /// The window could not be opened.
    pub fn run(self) -> Result<(), String> {
        let failed = Rc::new(RefCell::new(None));
        let report = failed.clone();
        gpui_platform::application()
            .with_assets(Assets::new())
            .run(move |cx: &mut App| {
                let opening = self.open(cx);
                cx.spawn(async move |cx| {
                    let opened = opening.await;
                    cx.update(|cx| {
                        if let Err(error) = opened {
                            *report.borrow_mut() = Some(error.to_string());
                            cx.quit();
                            return;
                        }
                        cx.on_window_closed(|cx, _| cx.quit()).detach();
                        cx.activate(true);
                    });
                })
                .detach();
            });
        let failure = failed.borrow_mut().take();
        failure.map_or(Ok(()), Err)
    }

    /// Opens the window on the desktop theme, 1200 by 800 pixels.
    fn open(self, cx: &mut App) -> Task<gpui::Result<WindowHandle<BrowserWindow>>> {
        bind_text_input_keys(cx);
        let mut theme = ThemeWatch::new();
        install_theme(&theme.poll().unwrap_or_default(), cx);
        HanFonts::install(HanShapes::of_session(), cx);
        let title = if self.captive {
            t!("Sign in to network")
        } else {
            "Danube"
        };
        let bounds = Bounds::centered(None, size(px(1200.0), px(800.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..Default::default()
            }),
            app_id: Some(derisk::APP_ID.to_owned()),
            window_min_size: Some(size(px(320.0), px(400.0))),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            cx.new(|cx| BrowserWindow::new(self, theme, window, cx))
        })
    }
}

impl BrowserWindow {
    fn new(
        wiring: Wiring,
        mut theme: ThemeWatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let weak = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, window, cx| {
            let _ = weak.update(cx, |this, cx| this.intercept(&event.keystroke, window, cx));
        });
        let activation = cx.observe_window_activation(window, |this, window, _| {
            this.send(Command::Focus(window.is_window_active()));
        });
        let woken = wiring.woken;
        let events = cx.spawn_in(window, async move |this, cx| {
            while woken.recv().await.is_ok() {
                if this.update_in(cx, Self::drain).is_err() {
                    break;
                }
            }
        });
        let themes = cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if let Some(theme) = theme.poll() {
                let installed = this.update(cx, |_, cx| {
                    install_theme(&theme, cx);
                    cx.refresh_windows();
                });
                if installed.is_err() {
                    break;
                }
            }
        });
        let mut this = Self {
            input: Rc::new(RefCell::new(PageInput::new(wiring.commands.clone()))),
            commands: wiring.commands,
            events: wiring.events,
            updates: wiring.updates,
            state: State::default(),
            derisk_behind: false,
            palette: 0,
            captive: wiring.captive,
            focus: cx.focus_handle(),
            remember: false,
            key_pin: cx.new(|cx| TextInput::new(cx).masked(true).placeholder("PIN")),
            find: None,
            tasks: vec![events, themes],
            watches: vec![intercept, activation],
        };
        this.drain(window, cx);
        window.focus(&this.focus, cx);
        this
    }
}
