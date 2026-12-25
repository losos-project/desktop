//! What the guest has said so far, and waiting for it to say more.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use app_windows_protocol::{Menu, Message, WindowInfo, WindowRef};

use super::Run;
use crate::frames::Picture;
use crate::stream::Event;

pub(super) struct Seen {
    pub(super) count: u64,
    pub(super) latest: Picture,
}

/// Everything the guest has said so far.
#[derive(Default)]
pub(super) struct World {
    pub(super) windows: BTreeMap<u32, WindowInfo>,
    pub(super) pictures: HashMap<u32, Seen>,
    pub(super) menus: HashMap<u32, Vec<Menu>>,
    pub(super) clipboard: Option<String>,
    /// Files the guest has saved, by the number `send` gave them.
    pub(super) saved: HashMap<u32, String>,
    pub(super) errors: Vec<String>,
    pub(super) lost: Option<String>,
}

impl Run {
    /// Takes in what the guest says until `done` or the time is up, and
    /// says which.
    pub(super) fn pump(&mut self, within: Duration, mut done: impl FnMut(&World) -> bool) -> bool {
        let deadline = Instant::now() + within;
        loop {
            if done(&self.world) {
                return true;
            }
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            let Ok(event) = self.events.recv_timeout(left) else {
                return done(&self.world);
            };
            self.take(event);
            while let Ok(event) = self.events.try_recv() {
                self.take(event);
            }
        }
    }

    fn take(&mut self, event: Event) {
        let world = &mut self.world;
        match event {
            Event::Message(Message::WindowOpened(info) | Message::WindowChanged(info)) => {
                world.windows.insert(info.window, info);
            }
            Event::Message(Message::WindowClosed(WindowRef { window })) => {
                world.windows.remove(&window);
                world.pictures.remove(&window);
            }
            Event::Message(Message::Menus(m)) => {
                world.menus.insert(m.window, m.menus);
            }
            Event::Message(Message::Clipboard(c)) => world.clipboard = Some(c.text),
            Event::Message(Message::FileSaved(f)) => {
                world.saved.insert(f.file, f.path);
            }
            Event::Message(Message::Error(e)) => {
                // A guest that never stops saying so does not get to fill
                // the report: a hundred of them, a kilobyte each.
                let message: String = e.message.chars().take(1024).collect();
                eprintln!("          the guest says: {message}");
                if world.errors.len() < 100 {
                    world.errors.push(message);
                }
            }
            Event::Message(_) => {}
            Event::Picture(window) => {
                if let Some(latest) = self.frames.take(window) {
                    let count = world.pictures.get(&window).map_or(0, |s| s.count) + 1;
                    world.pictures.insert(window, Seen { count, latest });
                }
            }
            Event::Lost(why) => world.lost = Some(why),
        }
    }

    pub(super) fn current(&self) -> Result<WindowInfo, String> {
        let id = self
            .current
            .ok_or("no window yet: a `window` step picks one")?;
        self.world
            .windows
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("window {id} has closed"))
    }

    pub(super) fn pictures(&self, window: u32) -> u64 {
        self.world.pictures.get(&window).map_or(0, |s| s.count)
    }
}
