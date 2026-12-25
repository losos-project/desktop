//! Keys, from the desktop to the guest window that has the keyboard.

use app_windows_protocol::{modifiers, Key, Message, WindowRef};
use smithay_client_toolkit::{
    reexports::client::{
        protocol::{wl_keyboard::WlKeyboard, wl_surface::WlSurface},
        Connection, QueueHandle,
    },
    seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
};

use super::shown::Role;
use super::App;

impl App {
    /// Lets go of every key held into a window that is losing the keyboard:
    /// their releases will go wherever the keyboard goes next.
    fn release_keys(&mut self) {
        let Some((window, _)) = self.focus else {
            return;
        };
        for code in self.held_keys.drain() {
            self.link.send(Message::Key(Key {
                window,
                code,
                pressed: false,
                modifiers: 0,
                text: None,
            }));
        }
    }

    pub(super) fn key(&mut self, event: &KeyEvent, pressed: bool) {
        let Some((window, _)) = self.focus else {
            return;
        };
        if pressed {
            self.held_keys.insert(event.raw_code);
        } else {
            self.held_keys.remove(&event.raw_code);
        }
        self.link.send(Message::Key(Key {
            window,
            code: event.raw_code,
            pressed,
            modifiers: self.modifiers,
            text: if pressed { event.utf8.clone() } else { None },
        }));
    }
}

impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        serial: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        let Some(window) = self.by_surface(surface) else {
            return;
        };
        self.focus = Some((window, serial));
        self.link.send(Message::Focus(WindowRef { window }));
        self.offer_clipboard();
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        _: u32,
    ) {
        let Some(window) = self.by_surface(surface) else {
            return;
        };
        self.release_keys();
        // A menu left open on the guest would stay over a window here that
        // the person has moved on from.
        let popups: Vec<u32> = self
            .windows
            .values()
            .filter(|s| s.info.parent == Some(window) && matches!(s.role, Role::Popup(_)))
            .map(|s| s.info.window)
            .collect();
        for popup in popups {
            self.link.send(Message::Close(WindowRef { window: popup }));
        }
        self.focus = None;
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, true);
    }

    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, true);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event, false);
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = [
            (m.shift, modifiers::SHIFT),
            (m.ctrl, modifiers::CONTROL),
            (m.alt, modifiers::ALT),
            (m.logo, modifiers::SUPER),
            (m.caps_lock, modifiers::CAPS_LOCK),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .fold(0, |bits, (_, bit)| bits | bit);
    }
}
