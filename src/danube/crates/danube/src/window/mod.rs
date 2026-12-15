//! The window: the page, and nothing of a browser's chrome. No toolbar,
//! address bar or tab strip: Danube is the web view, and derisk's command
//! palette and top-bar menus are its address bar and tabs, built from
//! what derisk.rs registers. Ctrl+L asks derisk for the palette, and the
//! window's title names the active tab. What the window still draws is
//! drawn with mcsapi's components in the desktop's theme: a progress
//! line while a page loads, a permission request's bar, a security key's
//! bar with its PIN field, the find bar (Ctrl+F), a crashed page's notice,
//! the link under the pointer, and toasts.
//!
//! The page is `WebKit`'s last frame for the active tab, painted as an
//! image; input over it goes back to `WebKit` (input/). GPUI runs here, on
//! the window's thread, and sleeps until `WebKit`'s thread wakes it.

mod bars;
mod chord;
mod events;
mod find;
mod open;
mod page;
mod render;
mod shortcuts;
mod state;
mod theme;

use std::cell::RefCell;
use std::rc::Rc;

use crossbeam_channel::{Receiver, Sender};
use gpui::{Entity, FocusHandle, Subscription, Task};
use mcsapi_components_gpui::TextInput;

pub use open::Wiring;

use crate::derisk::Update;
use crate::shared::{Command, Commands, Event};
use find::FindBar;
use page::PageInput;
use state::State;

/// The window's short side below which it is laid out for a phone.
const PHONE: f32 = 600.0;

pub struct BrowserWindow {
    commands: Commands,
    events: Receiver<Event>,
    /// The title and tabs, for derisk's menus (derisk.rs), whenever they
    /// change.
    updates: Sender<Update>,
    /// What `WebKit` has said so far.
    state: State,
    /// The last update did not fit the channel; send it again.
    derisk_behind: bool,
    /// Times Ctrl+L asked for derisk's palette, carried in each update.
    palette: u64,
    /// Captive portal sign-in: one page, no tabs.
    captive: bool,
    /// Where the page is and what the pointer and keys do over it.
    input: Rc<RefCell<PageInput>>,
    focus: FocusHandle,
    phone: Option<bool>,
    remember: bool,
    /// What the person types of a security key's PIN, cleared once it is
    /// sent and whenever the bar goes.
    key_pin: Entity<TextInput>,
    /// The find bar, while it is open.
    find: Option<FindBar>,
    /// The tasks and subscriptions that live as long as the window.
    #[expect(dead_code, reason = "held so that they are not dropped")]
    tasks: Vec<Task<()>>,
    #[expect(dead_code, reason = "held so that they are not dropped")]
    watches: Vec<Subscription>,
}

impl BrowserWindow {
    fn send(&self, command: Command) {
        self.commands.send(command);
    }

    /// Hands derisk the title and tabs its menus are built from. The
    /// channel is small and the window never waits on it: when derisk has
    /// fallen behind, the update goes with the next event instead.
    fn tell_derisk(&mut self) {
        let update = Update {
            title: self.state.title.clone(),
            tabs: self.state.tabs.clone(),
            active: self.state.active,
            filters: self.state.filters,
            palette: self.palette,
            extensions: self.state.extensions.clone(),
            history: self.state.history.clone(),
            bookmarks: self.state.bookmarks.clone(),
        };
        self.derisk_behind = self.updates.try_send(update).is_err();
    }

    /// Asks derisk for its command palette, the address bar. The captive
    /// portal window has no derisk thread, and its page is the one it was
    /// opened for.
    fn open_palette(&mut self) {
        if self.captive {
            return;
        }
        self.palette += 1;
        self.tell_derisk();
    }
}
