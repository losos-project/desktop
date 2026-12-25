//! What inotify says of the copies, and what of it goes back to the host.

use std::ffi::CString;
use std::fs;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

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

/// What goes back to the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Store(Copy),
    Remove(PathBuf),
}

/// What a tree's folders are watched for: a file written or moved in, a
/// folder made, anything removed or moved out.
const TREE_EVENTS: u32 = libc::IN_CLOSE_WRITE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_CREATE
    | libc::IN_DELETE;

impl Staging {
    fn add_watch(&self, dir: &Path, mask: u32) -> io::Result<i32> {
        let dir = CString::new(dir.as_os_str().as_bytes())?;
        // SAFETY: dir is NUL-ended; the fd is ours.
        let wd = unsafe { libc::inotify_add_watch(self.inotify.as_raw_fd(), dir.as_ptr(), mask) };
        if wd < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(wd)
        }
    }

    /// Watches the folder `dir` and every folder in it, and returns the
    /// files already there, for a folder that came into the copy with
    /// files in it.
    pub(super) fn watch_tree(&self, dir: &Copy) -> io::Result<Vec<Copy>> {
        let mut files = Vec::new();
        let mut pending = vec![dir.clone()];
        while let Some(dir) = pending.pop() {
            let wd = self.add_watch(&dir.local, TREE_EVENTS)?;
            self.watches
                .lock()
                .unwrap()
                .insert(wd, Watch::Tree(dir.clone()));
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
    pub(super) fn changes(&self, wd: i32, mask: u32, name: &[u8]) -> Vec<Change> {
        if mask & libc::IN_IGNORED != 0 {
            self.watches.lock().unwrap().remove(&wd);
            return Vec::new();
        }
        let Some(watch) = self.watches.lock().unwrap().get(&wd).cloned() else {
            return Vec::new();
        };
        let name = std::ffi::OsStr::from_bytes(name);
        match watch {
            Watch::File(copy) => {
                let written = mask & (libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) != 0;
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
                let removed = mask & (libc::IN_DELETE | libc::IN_MOVED_FROM) != 0;
                if removed {
                    return vec![Change::Remove(child.host)];
                }
                if mask & libc::IN_ISDIR != 0 {
                    if mask & (libc::IN_CREATE | libc::IN_MOVED_TO) == 0 {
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
                } else if mask & (libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO) != 0 {
                    vec![Change::Store(child)]
                } else {
                    Vec::new()
                }
            }
        }
    }

    pub(super) fn watch(&self, copy: Copy) -> io::Result<()> {
        let dir = copy.local.parent().unwrap_or(Path::new("/"));
        let wd = self.add_watch(dir, libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO)?;
        self.watches.lock().unwrap().insert(wd, Watch::File(copy));
        Ok(())
    }
}

/// The watch, mask and file name of each inotify event in `buf`.
pub(super) fn events(buf: &[u8]) -> Vec<(i32, u32, Vec<u8>)> {
    let head = std::mem::size_of::<libc::inotify_event>();
    let mut out = Vec::new();
    let mut at = 0;
    while at + head <= buf.len() {
        // SAFETY: at least `head` bytes remain; read_unaligned copes with
        // the buffer's alignment.
        let event: libc::inotify_event =
            unsafe { std::ptr::read_unaligned(buf[at..].as_ptr().cast()) };
        let name_end = (at + head + event.len as usize).min(buf.len());
        let name = &buf[at + head..name_end];
        let name = name.split(|b| *b == 0).next().unwrap_or(&[]).to_vec();
        out.push((event.wd, event.mask, name));
        at = name_end;
    }
    out
}

#[cfg(test)]
mod tests;
