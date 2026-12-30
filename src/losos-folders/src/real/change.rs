//! A file's size, times and permissions, as an app changes them.

use std::fs::File;
use std::time::SystemTime;

use fuser::{Errno, SetAttr, TimeOrNow};
use rustix::fs::{self, AtFlags, Timespec, Timestamps, CWD, UTIME_NOW, UTIME_OMIT};

use super::{Outcome, Real};

impl Real {
    /// Changes what `changes` names. `open` is the file, if the app has it
    /// open: it may shorten one then that it could not open again.
    pub fn change(&self, changes: &SetAttr, open: Option<&File>) -> Outcome<()> {
        let now = fs::fstat(&*self.0).map_err(Self::errno)?;
        let other = |new: Option<u32>, old: u32| new.is_some_and(|new| new != old);
        if other(changes.uid, now.st_uid) || other(changes.gid, now.st_gid) {
            return Err(Errno::EPERM);
        }
        if let Some(mode) = changes.mode {
            fs::chmod(self.path(), Self::mode(mode.bits())).map_err(Self::errno)?;
        }
        if let Some(size) = changes.size {
            match open {
                Some(file) => file.set_len(size)?,
                None => File::options()
                    .write(true)
                    .open(self.path())?
                    .set_len(size)?,
            }
        }
        if changes.atime.is_some() || changes.mtime.is_some() {
            let times = Timestamps {
                last_access: Self::time(changes.atime),
                last_modification: Self::time(changes.mtime),
            };
            fs::utimensat(CWD, self.path(), &times, AtFlags::empty()).map_err(Self::errno)?;
        }
        Ok(())
    }

    fn time(time: Option<TimeOrNow>) -> Timespec {
        let special = |tv_nsec| Timespec { tv_sec: 0, tv_nsec };
        match time {
            None => special(UTIME_OMIT),
            Some(TimeOrNow::Now) => special(UTIME_NOW),
            Some(TimeOrNow::SpecificTime(time)) => {
                let since = time
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default();
                Timespec {
                    tv_sec: i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
                    tv_nsec: i64::from(since.subsec_nanos()),
                }
            }
        }
    }
}
