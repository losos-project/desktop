//! What the guest says, and which of it is fit to act on.

use app_windows_protocol::{Clipboard, Message, WindowInfo, WindowRef};

use super::App;
use crate::derisk::Register;
use crate::entries;
use crate::stream::Event;

impl App {
    pub(super) fn event(&mut self, event: Event) {
        match event {
            Event::Message(Message::WindowOpened(info) | Message::WindowChanged(info))
                if !self.acceptable(&info) => {}
            Event::Message(Message::WindowOpened(info)) => self.open(info),
            Event::Message(Message::WindowChanged(info)) => self.changed(&info),
            Event::Message(Message::WindowClosed(WindowRef { window })) => self.close(window),
            Event::Message(Message::Menus(menus)) => {
                if let (Some(bridge), Some(shown)) = (&self.bridge, self.windows.get(&menus.window))
                {
                    bridge.register(Register {
                        window: menus.window,
                        app_id: entries::app_id(&self.options.prefix, &shown.info.app),
                        title: shown.info.title.clone(),
                        menus: menus.menus,
                    });
                }
            }
            Event::Message(Message::Clipboard(Clipboard { text })) => {
                *self.clipboard.lock().unwrap() = Some(text);
                self.offer_pending = true;
                self.offer_clipboard();
            }
            Event::Message(Message::Apps(apps)) => (self.options.on_apps)(&apps),
            Event::Message(Message::Error(e)) => {
                eprintln!("app-windows: the guest says: {}", e.message);
            }
            Event::Message(_) => {}
            Event::Picture(window) => self.draw(window),
            Event::Lost(why) => self.lost = Some(why),
        }
    }

    /// Whether what the guest says of a window is something to draw: a
    /// size that is a size, a place that is a place, no parent that is its
    /// own descendant, and no more windows than a person has use for. The
    /// guest is another machine's, and these numbers become buffers.
    fn acceptable(&self, info: &WindowInfo) -> bool {
        let size = |v: f64| v.is_finite() && v > 0.0 && v <= 16384.0;
        let place = |v: f64| v.is_finite() && v.abs() <= 1.0e6;
        let known = self.windows.contains_key(&info.window);
        let mut up = info.parent;
        let mut steps = 0;
        while let Some(parent) = up {
            steps += 1;
            if parent == info.window || steps > self.windows.len() + 1 {
                eprintln!(
                    "app-windows: window {} is its own ancestor; ignored",
                    info.window
                );
                return false;
            }
            up = self.windows.get(&parent).and_then(|s| s.info.parent);
        }
        let ok = size(info.width)
            && size(info.height)
            && place(info.x)
            && place(info.y)
            && (known || self.windows.len() < 512);
        if !ok {
            eprintln!(
                "app-windows: window {} has no usable size or place, or there are too many; ignored",
                info.window
            );
        }
        ok
    }
}
