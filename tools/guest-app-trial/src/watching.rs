//! An app's windows, as they come out of the system.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::{Duration, Instant},
};

use app_trial::{
    Failure,
    seen::{Outcome, Seen},
};
use app_windows_protocol::{Launch, Message, Video, WindowInfo, WindowRef};

use crate::{client::Client, entry::Entry, picture::Picture};

/// How long an app has, in seconds.
#[derive(Clone, Copy)]
pub enum Wait {
    /// For the windows that are open already.
    Others = 3,
    /// For a window with something in it.
    Drawn = 60,
    /// How long that window has to stay.
    Stays = 20,
    /// However its windows come and go.
    Longest = 120,
}

impl Wait {
    pub const fn time(self) -> Duration {
        Duration::from_secs(self as u64)
    }
}

struct Shown {
    title: String,
    picture: Picture,
    drawn: Option<Instant>,
}

pub struct Watching<'a> {
    client: &'a mut Client,
    /// Whether a window's app is a part of the system, such as a question of
    /// its firewall.
    is_systems: &'a dyn Fn(&str) -> bool,
    entry: &'a Entry,
    others: BTreeSet<u32>,
    windows: BTreeMap<u32, Shown>,
    launched: Instant,
    /// When the first window came, and when one first had something in it.
    first: Option<Duration>,
    drawn: Option<Duration>,
    titles: Vec<String>,
    said: Vec<String>,
}

impl<'a> Watching<'a> {
    /// Opens the app, and watches its windows until it is clear what came
    /// of it. Their last pictures are saved in `out`.
    pub fn over(
        client: &'a mut Client,
        is_systems: &'a dyn Fn(&str) -> bool,
        entry: &'a Entry,
        out: &Path,
    ) -> Result<Seen, Failure> {
        let mut watching = Self {
            client,
            is_systems,
            entry,
            others: BTreeSet::new(),
            windows: BTreeMap::new(),
            launched: Instant::now(),
            first: None,
            drawn: None,
            titles: Vec::new(),
            said: Vec::new(),
        };
        watching.pass_over_others()?;
        let launch = Launch::new(entry.id(), None);
        watching.client.send(&Message::Launch(launch))?;
        watching.launched = Instant::now();
        let outcome = loop {
            if let Some(outcome) = watching.outcome() {
                break outcome;
            }
            if let Some(message) = watching.client.next()? {
                watching.take(message)?;
            }
        };
        watching.end(outcome, out)
    }

    fn pass_over_others(&mut self) -> Result<(), Failure> {
        self.client.send(&Message::Watch)?;
        let started = Instant::now();
        while started.elapsed() < Wait::Others.time() {
            if let Some(Message::WindowOpened(window)) = self.client.next()? {
                self.others.insert(window.window);
            }
        }
        Ok(())
    }

    fn take(&mut self, message: Message) -> Result<(), Failure> {
        match message {
            Message::WindowOpened(window) | Message::WindowChanged(window) => {
                self.window(window)?;
            }
            Message::WindowClosed(WindowRef { window }) => {
                self.windows.remove(&window);
            }
            Message::Video(video) => self.video(&video)?,
            Message::Error(error) => self.said.push(error.message),
            _ => {}
        }
        Ok(())
    }

    fn window(&mut self, window: WindowInfo) -> Result<(), Failure> {
        let is_apps = window.app == self.entry.id() || !(self.is_systems)(&window.app);
        if self.others.contains(&window.window) || !is_apps {
            return Ok(());
        }
        self.first.get_or_insert(self.launched.elapsed());
        if let Some(shown) = self.windows.get_mut(&window.window) {
            shown.title = window.title;
            return Ok(());
        }
        self.titles.push(window.title.clone());
        let shown = Shown {
            title: window.title,
            picture: Picture::new()?,
            drawn: None,
        };
        self.windows.insert(window.window, shown);
        Ok(())
    }

    fn video(&mut self, video: &Video) -> Result<(), Failure> {
        let Some(shown) = self.windows.get_mut(&video.window) else {
            return Ok(());
        };
        if let Err(failure) = shown.picture.take(&video.data) {
            self.said
                .push(format!("a picture can't be read: {failure}"));
            let window = video.window;
            return self.client.send(&Message::Keyframe(WindowRef { window }));
        }
        if !shown.picture.is_drawn() {
            shown.drawn = None;
        } else if shown.drawn.is_none() {
            shown.drawn = Some(Instant::now());
            self.drawn.get_or_insert(self.launched.elapsed());
        }
        Ok(())
    }

    /// What came of it, once that is clear.
    fn outcome(&self) -> Option<Outcome> {
        let mut drawn = self.windows.values().filter_map(|shown| shown.drawn);
        let stayed = |since: Instant| since.elapsed() >= Wait::Stays.time();
        if drawn.clone().any(stayed) {
            return Some(Outcome::Opened);
        }
        let passed = self.launched.elapsed();
        let waits = passed < Wait::Drawn.time() || drawn.next().is_some();
        if waits && passed < Wait::Longest.time() {
            return None;
        }
        Some(if !self.windows.is_empty() {
            Outcome::Empty
        } else if self.first.is_some() {
            Outcome::Ended
        } else {
            Outcome::NoWindow
        })
    }

    fn end(mut self, outcome: Outcome, out: &Path) -> Result<Seen, Failure> {
        for (id, shown) in &self.windows {
            shown.picture.save(&out.join(format!("window-{id}.ppm")))?;
        }
        let open: Vec<_> = self
            .windows
            .into_values()
            .map(|shown| shown.title)
            .collect();
        let titles = if open.is_empty() { self.titles } else { open };
        let millis = |time: Duration| u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        self.said.dedup();
        let seen = Seen::new(outcome, self.said);
        Ok(seen.with(titles, self.first.map(millis), self.drawn.map(millis)))
    }
}

#[cfg(test)]
mod tests;
