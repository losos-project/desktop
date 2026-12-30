//! What everyone may know of a folder: that it is there.

use std::time::SystemTime;

use fuser::{Errno, FileAttr, FileType, INodeNo};

use super::{Access, View};
use crate::real::Outcome;

impl View {
    /// The attributes, for anyone who asks: it is no secret that a folder is
    /// there. What is in one is, once the person has said no.
    pub(crate) fn known_attr(&self, number: u64) -> Outcome<FileAttr> {
        match self.access(number) {
            Access::Shut => Err(Errno::EACCES),
            Access::Open | Access::Ask(_) => self.attr(number),
        }
    }

    pub(crate) fn attr(&self, number: u64) -> Outcome<FileAttr> {
        match self.node(number)?.real() {
            Some((_, real)) => real.attr(number),
            None => Ok(Self::way(number)),
        }
    }

    /// A folder of this file system's own, which nobody writes in.
    pub(super) fn way(number: u64) -> FileAttr {
        let start = SystemTime::UNIX_EPOCH;
        FileAttr {
            ino: INodeNo(number),
            size: 0,
            blocks: 0,
            atime: start,
            mtime: start,
            ctime: start,
            crtime: start,
            kind: FileType::Directory,
            perm: 0o500,
            nlink: 2,
            uid: rustix::process::getuid().as_raw(),
            gid: rustix::process::getgid().as_raw(),
            rdev: 0,
            blksize: 4096,
            flags: 0,
        }
    }
}
