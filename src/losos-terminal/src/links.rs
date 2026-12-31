//! What a program in the container makes in the home folder itself.

use std::io::Result;
use std::mem::MaybeUninit;
use std::os::unix::fs::symlink;
use std::thread;
use std::time::Duration;

use rustix::fs::inotify::{CreateFlags, Reader, WatchFlags, add_watch, init};

use crate::config::Shared;
use crate::home::Home;

/// `git clone` in `~` makes a folder in the terminal's own home. A link in
/// the person's shows it to them, and is gone when the folder is.
#[derive(Debug)]
pub struct Links(Home);

impl Links {
    /// Keeps the links for as long as this program runs.
    pub fn keep(home: Home) {
        if home.shared() != Shared::Folders {
            return;
        }
        let links = Self(home);
        links.match_up();
        thread::spawn(move || {
            if let Err(error) = links.watch() {
                tracing::warn!(%error, "new folders of the terminal are not linked");
            }
        });
    }

    fn watch(&self) -> Result<()> {
        let watch = init(CreateFlags::CLOEXEC)?;
        let changes = WatchFlags::CREATE | WatchFlags::DELETE | WatchFlags::MOVE;
        add_watch(&watch, self.0.own(), changes)?;
        let mut buffer = [MaybeUninit::uninit(); 4096];
        let mut changes = Reader::new(watch, &mut buffer);
        loop {
            changes.next()?;
            // Some editors make a file to see if they can, and delete it.
            thread::sleep(Duration::from_millis(200));
            while !changes.is_buffer_empty() {
                changes.next()?;
            }
            self.match_up();
        }
    }

    fn match_up(&self) {
        let own = self.0.own();
        for name in Home::visible(&own) {
            let theirs = self.0.theirs().join(&name);
            // Whatever the person has under that name stays.
            if std::fs::symlink_metadata(&theirs).is_err()
                && let Err(error) = symlink(own.join(&name), &theirs)
            {
                tracing::warn!(%error, link = %theirs.display(), "no link");
            }
        }
        for name in Home::visible(self.0.theirs()) {
            let gone = |target| std::fs::symlink_metadata(target).is_err();
            if self.0.link(&name).is_some_and(gone) {
                let _ = std::fs::remove_file(self.0.theirs().join(&name));
            }
        }
    }
}

#[cfg(test)]
mod tests;
