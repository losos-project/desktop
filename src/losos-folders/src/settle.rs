//! Answering the kernel with what an operation came to.

use std::sync::Arc;
use std::time::Duration;

use fuser::{Errno, FileAttr, FileHandle, FopenFlags, Generation, INodeNo};
use fuser::{ReplyAttr, ReplyCreate, ReplyData, ReplyEmpty, ReplyEntry, ReplyOpen, ReplyStatfs};
use fuser::{ReplyDirectory, ReplyWrite};
use rustix::fs::StatVfs;

use crate::handles::Listed;
use crate::real::Outcome;

/// How long the kernel goes by what it was told. The person's own programs
/// change these files too.
const FRESH: Duration = Duration::from_secs(1);

/// A reply that a `T` answers.
pub trait Settle<T>: Refuse {
    fn give(self, value: T);

    fn settle(self, outcome: Outcome<T>) {
        match outcome {
            Ok(value) => self.give(value),
            Err(errno) => self.refuse(errno),
        }
    }
}

/// A reply that can be an error, as every one can.
pub trait Refuse: Send + Sized + 'static {
    fn refuse(self, errno: Errno);
}

macro_rules! refuse {
    ($($reply:ty),*) => {
        $(impl Refuse for $reply {
            fn refuse(self, errno: Errno) {
                self.error(errno);
            }
        })*
    };
}

refuse!(
    ReplyAttr,
    ReplyCreate,
    ReplyData,
    ReplyDirectory,
    ReplyEmpty,
    ReplyEntry,
    ReplyOpen,
    ReplyStatfs,
    ReplyWrite
);

impl Settle<FileAttr> for ReplyAttr {
    fn give(self, attr: FileAttr) {
        self.attr(&FRESH, &attr);
    }
}

impl Settle<FileAttr> for ReplyEntry {
    fn give(self, attr: FileAttr) {
        self.entry(&FRESH, &attr, Generation(0));
    }
}

impl Settle<(FileAttr, u64)> for ReplyCreate {
    fn give(self, (attr, handle): (FileAttr, u64)) {
        self.created(
            &FRESH,
            &attr,
            Generation(0),
            FileHandle(handle),
            FopenFlags::empty(),
        );
    }
}

impl Settle<Vec<u8>> for ReplyData {
    fn give(self, data: Vec<u8>) {
        self.data(&data);
    }
}

impl Settle<()> for ReplyEmpty {
    fn give(self, (): ()) {
        self.ok();
    }
}

impl Settle<u64> for ReplyOpen {
    fn give(self, handle: u64) {
        self.opened(FileHandle(handle), FopenFlags::empty());
    }
}

/// A folder's names, from the one at a place on, as many as fit.
impl Settle<(Arc<Vec<Listed>>, u64)> for ReplyDirectory {
    fn give(mut self, (names, from): (Arc<Vec<Listed>>, u64)) {
        for (at, one) in (1..)
            .zip(names.iter())
            .skip(usize::try_from(from).unwrap_or(usize::MAX))
        {
            if self.add(INodeNo(one.number), at, one.kind, &one.name) {
                break;
            }
        }
        self.ok();
    }
}

impl Settle<u32> for ReplyWrite {
    fn give(self, size: u32) {
        self.written(size);
    }
}

impl Settle<StatVfs> for ReplyStatfs {
    fn give(self, s: StatVfs) {
        let small = |value: u64| u32::try_from(value).unwrap_or(u32::MAX);
        let (block, name, piece) = (small(s.f_bsize), small(s.f_namemax), small(s.f_frsize));
        self.statfs(
            s.f_blocks, s.f_bfree, s.f_bavail, s.f_files, s.f_ffree, block, name, piece,
        );
    }
}
