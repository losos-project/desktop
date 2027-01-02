//! What the guest changes of a window that is open here, up to closing it.

use app_windows_protocol::{Button, Message, WindowInfo, WindowKind};

use super::shown::{rounded, Role};
use super::App;
use crate::derisk::Place;
use crate::entries;

impl App {
    pub(super) fn changed(&mut self, info: &WindowInfo) {
        let Some(shown) = self.windows.get_mut(&info.window) else {
            return;
        };
        let old = std::mem::replace(&mut shown.info, info.clone());
        if let Role::Toplevel(window) = &shown.role {
            if old.title != info.title {
                window.set_title(info.title.clone());
            }
            // A game or a film took the guest's whole screen, or gave it back.
            match (old.kind, info.kind) {
                (WindowKind::Fullscreen, WindowKind::Fullscreen) => {}
                (_, WindowKind::Fullscreen) => window.set_fullscreen(None),
                (WindowKind::Fullscreen, _) => window.unset_fullscreen(),
                _ => {}
            }
            let resized =
                (old.width - info.width).abs() > 0.5 || (old.height - info.height).abs() > 0.5;
            let moved = (old.x - info.x).abs() > 0.5 || (old.y - info.y).abs() > 0.5;
            if resized && !shown.sized_here {
                shown.size = rounded(info.width, info.height);
            }
            // The guest took the tile's size: the window goes back to it.
            if let Some((w, h)) = shown.placing {
                if (info.width - f64::from(w)).abs() <= 1.0
                    && (info.height - f64::from(h)).abs() <= 1.0
                {
                    shown.placing = None;
                    if let Some(bridge) = &self.bridge {
                        bridge.place(Place {
                            window: info.window,
                            app_id: entries::app_id(&self.options.prefix, &info.app),
                            title: info.title.clone(),
                            tile: true,
                        });
                    }
                }
            }
            // The title bar is being dragged on the guest: from here on the
            // desktop moves the window, and the guest is let go of.
            if moved && !resized {
                if let (Some(press), Some(seat)) = (self.press, &self.seat) {
                    if press.window == info.window {
                        self.link.send(Message::Button(Button {
                            window: info.window,
                            button: 0,
                            pressed: false,
                            x: press.x,
                            y: press.y,
                        }));
                        window.move_(seat, press.serial);
                        self.press = None;
                        self.swallow_release = true;
                    }
                }
            }
        } else if matches!(shown.role, Role::Popup(_)) {
            let Some(parent) = info.parent.and_then(|p| self.windows.get(&p)) else {
                return;
            };
            let (sx, sy) = parent.stretch();
            let size = rounded(info.width * sx, info.height * sy);
            let positioner = self.positioner(info, parent).ok();
            let Some(shown) = self.windows.get_mut(&info.window) else {
                return;
            };
            shown.size = size;
            if let (Role::Popup(popup), Some(positioner)) = (&shown.role, positioner) {
                popup.reposition(&positioner, 0);
            }
        }
    }

    pub(super) fn close(&mut self, window: u32) {
        self.dismissed.remove(&window);
        // Popups go before what they belong to, as Wayland wants.
        let children: Vec<u32> = self
            .windows
            .values()
            .filter(|s| s.info.parent == Some(window) && s.info.window != window)
            .map(|s| s.info.window)
            .collect();
        for child in children {
            if matches!(
                self.windows.get(&child).map(|s| &s.role),
                Some(Role::Popup(_))
            ) {
                self.close(child);
            }
        }
        if let Some(shown) = self.windows.remove(&window) {
            if let Some(viewport) = &shown.viewport {
                viewport.destroy();
            }
        }
        self.frames.take(window);
        if self.focus.is_some_and(|(w, _)| w == window) {
            self.focus = None;
        }
        if self.under_pointer == Some(window) {
            self.under_pointer = None;
        }
    }
}
