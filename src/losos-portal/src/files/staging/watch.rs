//! What inotify says of the copies, and what of it goes back to the host.

use std::fs;
use std::io;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use nix::sys::inotify::{AddWatchFlags, InotifyEvent};
use tracing::warn;

use super::{Copy, Staging};

/// What one inotify watch is for.
#[derive(Clone, Debug)]
pub(super) enum Watch {
    /// A file picked alone, watched through its folder.
    File(Copy),
    /// One folder of a folder's copy, all of whose files go back.
    Tree(Copy),
}

impl Watch {
    /// A file was written, or moved in.
    fn stored() -> AddWatchFlags {
        AddWatchFlags::IN_CLOSE_WRITE | AddWatchFlags::IN_MOVED_TO
    }

    /// Anything was removed, or moved out.
    fn removed() -> AddWatchFlags {
        AddWatchFlags::IN_DELETE | AddWatchFlags::IN_MOVED_FROM
    }

    /// What the folder is watched for.
    fn events(&self) -> AddWatchFlags {
        match self {
            Watch::File(_) => Watch::stored(),
            Watch::Tree(_) => Watch::stored() | Watch::removed() | AddWatchFlags::IN_CREATE,
        }
    }
}

/// What goes back to the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Store(Copy),
    Remove(PathBuf),
}

impl Staging {
    /// What the events that come within `wait` ask to go back to the host,
    /// or `None` when none came or they cannot be read.
    pub(super) fn next_changes(&self, wait: PollTimeout) -> Option<Vec<Change>> {
        let mut inotify = [PollFd::new(self.inotify.as_fd(), PollFlags::POLLIN)];
        if poll(&mut inotify, wait).ok()? == 0 {
            return None;
        }
        let events = self.inotify.read_events().ok()?;
        Some(events.iter().flat_map(|e| self.changes(e)).collect())
    }

    fn add_watch(&self, dir: &Path, watch: Watch) -> io::Result<()> {
        let wd = self.inotify.add_watch(dir, watch.events())?;
        self.watches.lock().unwrap().insert(wd, watch);
        Ok(())
    }

    /// Watches the folder `dir` and every folder in it, and returns the
    /// files already there, for a folder that came into the copy with
    /// files in it.
    pub(super) fn watch_tree(&self, dir: &Copy) -> io::Result<Vec<Copy>> {
        let mut files = Vec::new();
        let mut pending = vec![dir.clone()];
        while let Some(dir) = pending.pop() {
            self.add_watch(&dir.local, Watch::Tree(dir.clone()))?;
            for entry in fs::read_dir(&dir.local)?.flatten() {
                let child = dir.child(&entry.file_name());
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => pending.push(child),
                    Ok(kind) if kind.is_file() => files.push(child),
                    // Links and the rest stay in the machine.
                    _ => {}
                }
            }
        }
        Ok(files)
    }

    /// What one event asks to go back to the host.
    fn changes(&self, event: &InotifyEvent) -> Vec<Change> {
        let (wd, mask) = (event.wd, event.mask);
        if mask.contains(AddWatchFlags::IN_IGNORED) {
            self.watches.lock().unwrap().remove(&wd);
            return Vec::new();
        }
        let Some(watch) = self.watches.lock().unwrap().get(&wd).cloned() else {
            return Vec::new();
        };
        let name = event.name.as_deref().unwrap_or_default();
        match watch {
            Watch::File(copy) => {
                let written = mask.intersects(Watch::stored());
                if written && copy.local.file_name() == Some(name) {
                    vec![Change::Store(copy)]
                } else {
                    Vec::new()
                }
            }
            Watch::Tree(dir) => {
                if name.is_empty() {
                    return Vec::new();
                }
                let child = dir.child(name);
                if mask.intersects(Watch::removed()) {
                    return vec![Change::Remove(child.host)];
                }
                if mask.contains(AddWatchFlags::IN_ISDIR) {
                    if !mask.intersects(AddWatchFlags::IN_CREATE | AddWatchFlags::IN_MOVED_TO) {
                        return Vec::new();
                    }
                    // A folder made or moved in: watch it, and send what
                    // is already in it.
                    match self.watch_tree(&child) {
                        Ok(files) => files.into_iter().map(Change::Store).collect(),
                        Err(e) => {
                            warn!(folder = %child.local.display(), error = %e, "not watched");
                            Vec::new()
                        }
                    }
                } else if mask.intersects(Watch::stored()) {
                    vec![Change::Store(child)]
                } else {
                    Vec::new()
                }
            }
        }
    }

    pub(super) fn watch(&self, copy: Copy) -> io::Result<()> {
        let dir = copy.local.parent().unwrap_or(Path::new("/")).to_owned();
        self.add_watch(&dir, Watch::File(copy))
    }
}

#[cfg(test)]
mod tests;
