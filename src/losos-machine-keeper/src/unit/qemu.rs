//! A machine's QEMU, from its unit: whether it runs, and asking it to end.

use std::{
    env,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use losos_vm::Monitor;

use crate::{Error, Note, Result, unit::Unit};

impl Unit {
    /// Waits until QEMU listens, so that one which ends at once, as over a
    /// disk that is in use, is a start that failed.
    ///
    /// # Errors
    /// It has ended.
    pub fn ready(&self) -> Result<()> {
        let socket = self.folder().join("monitor.sock");
        let qemu = Path::new("/proc").join(env::var("MAINPID").unwrap_or_default());
        let end = Instant::now() + Duration::from_secs(60);
        while Monitor::at(&socket).is_err() {
            if !qemu.exists() || Instant::now() > end {
                return Err(Error::Silent("its QEMU has ended".to_owned()));
            }
            thread::sleep(Duration::from_millis(100));
        }
        // Not again by itself, should the power go.
        self.store.note(&self.name, Note::Resume, false)
    }

    /// Asks the machine to shut down, for as long as its unit lets it.
    ///
    /// # Errors
    /// Its QEMU refuses.
    pub fn stop(&self) -> Result<()> {
        match Monitor::at(&self.folder().join("monitor.sock")) {
            // Gone already.
            Err(losos_vm::Error::Monitor(_)) => Ok(()),
            monitor => {
                let mut monitor = monitor?;
                Unit::ask_to_end(&self.name, &mut monitor)?;
                if !monitor.ends(Duration::from_secs(105))? {
                    tracing::warn!("{} has not shut down", self.name.text());
                }
                Ok(())
            }
        }
    }
}
