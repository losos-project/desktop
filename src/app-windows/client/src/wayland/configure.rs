//! What the desktop decides of a window: its size, and that it is to close.

use app_windows_protocol::{Message, Resize, WindowKind, WindowRef};
use smithay_client_toolkit::{
    reexports::client::{Connection, QueueHandle},
    shell::{
        xdg::{
            popup::{Popup, PopupConfigure, PopupHandler},
            window::{Window, WindowConfigure, WindowHandler},
        },
        WaylandSurface,
    },
};

use super::shown::{rounded, Turn};
use super::App;
use crate::derisk::Place;
use crate::entries;

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window) {
        // The guest decides: an unsaved document asks first, as it would
        // on the guest's own screen.
        if let Some(id) = self.by_surface(window.wl_surface()) {
            self.link.send(Message::Close(WindowRef { window: id }));
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        window: &Window,
        configure: WindowConfigure,
        _: u32,
    ) {
        let Some(id) = self.by_surface(window.wl_surface()) else {
            return;
        };
        let Some(shown) = self.windows.get_mut(&id) else {
            return;
        };
        if let (Some(w), Some(h)) = configure.new_size {
            let size = (w.get(), h.get());
            let first = !std::mem::replace(&mut shown.placed, true);
            if size != shown.size {
                shown.size = size;
                shown.resized = true;
                let tiled =
                    configure.is_tiled() && !configure.is_maximized() && !configure.is_fullscreen();
                shown.sized_here = tiled || configure.is_maximized() || configure.is_fullscreen();
                // A new window that is not the tile's size floats, at its
                // own size as near as derisk lets it, while the guest is
                // asked for the tile's; changed() tiles it again once the
                // guest has it. Meanwhile derisk's floating size is not
                // asked of the guest.
                let fits = (shown.info.width - f64::from(size.0)).abs() <= 1.0
                    && (shown.info.height - f64::from(size.1)).abs() <= 1.0;
                if first && tiled && !fits {
                    if let Some(bridge) = &self.bridge {
                        shown.placing = Some(size);
                        bridge.place(Place {
                            window: id,
                            app_id: entries::app_id(&self.options.prefix, &shown.info.app),
                            title: shown.info.title.clone(),
                            tile: false,
                        });
                    }
                }
                if shown.placing.is_some_and(|target| target != size) {
                    // Floating while the guest resizes: drawn at the guest's
                    // own size rather than derisk's floating frame, which a
                    // floating window may differ from, so it grows to the
                    // tile's size as the guest does and has no bars meanwhile.
                    shown.size = rounded(shown.info.width, shown.info.height);
                } else if shown.info.kind == WindowKind::Fullscreen {
                    // As large as the guest's screen already, and drawn here
                    // as large as this one: another size would leave part of
                    // it off the guest's screen.
                    shown.asked = None;
                } else if shown.asked != Some(size) {
                    shown.asked = Some(size);
                    let (width, height) = (f64::from(size.0), f64::from(size.1));
                    self.link.send(Message::Resize(Resize {
                        window: id,
                        width,
                        height,
                    }));
                }
            }
        } else {
            shown.sized_here = false;
        }
        shown.turn = Turn::Ready;
        self.draw(id);
    }
}

impl PopupHandler for App {
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        popup: &Popup,
        _: PopupConfigure,
    ) {
        let Some(id) = self.by_surface(popup.wl_surface()) else {
            return;
        };
        if let Some(shown) = self.windows.get_mut(&id) {
            shown.turn = Turn::Ready;
        }
        self.draw(id);
    }

    fn done(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup) {
        // Dismissed here, by a click outside it: closed on the guest too.
        let Some(id) = self.by_surface(popup.wl_surface()) else {
            return;
        };
        self.windows.remove(&id);
        self.dismissed.insert(id);
        self.link.send(Message::Close(WindowRef { window: id }));
    }
}
