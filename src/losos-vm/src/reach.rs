//! Where a machine's monitor is, by the machine's name.

use std::{
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use crate::{Error, Monitor, Result};

impl Monitor {
    /// The monitor of the running machine `name`.
    ///
    /// # Errors
    /// It is no machine's name, or the machine does not run.
    pub fn of(name: &str) -> Result<Monitor> {
        Monitor::at(&Monitor::socket(name)?)
    }

    /// The same, for a machine whose QEMU has only just started and may not
    /// listen yet.
    ///
    /// # Errors
    /// As [`Monitor::of`], once `patience` is over.
    pub fn soon(name: &str, patience: Duration) -> Result<Monitor> {
        let socket = Monitor::socket(name)?;
        let end = Instant::now() + patience;
        loop {
            match Monitor::at(&socket) {
                Err(Error::Monitor(_)) if Instant::now() < end => {
                    thread::sleep(Duration::from_millis(100));
                }
                monitor => return monitor,
            }
        }
    }

    /// Where the machine's unit has QEMU listen.
    fn socket(name: &str) -> Result<PathBuf> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        if name.is_empty() || !name.bytes().all(plain) {
            return Err(Error::Name(name.to_owned()));
        }
        Ok(Path::new("/run/losos-vm").join(name).join("monitor.sock"))
    }
}
