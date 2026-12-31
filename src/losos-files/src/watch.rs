//! Waiting for the files machine, which mounts what it is given by itself.

use std::thread;
use std::time::{Duration, Instant};

use miette::{bail, Result};

use crate::{FilesMachine, Listed};

impl FilesMachine {
    /// Waits for it to list the volume with `serial`, which a person calls
    /// `drive`. It may only just have been started for it.
    ///
    /// # Errors
    /// It does not answer, or does not find it.
    pub fn wait_for(self, serial: &str, drive: &str) -> Result<Listed> {
        let (start, mut answered) = (Instant::now(), None);
        loop {
            match self.find(serial) {
                Some(Some(listed)) => return Ok(listed),
                Some(None) => {
                    let since: &mut Instant = answered.get_or_insert_with(Instant::now);
                    if since.elapsed() > Duration::from_mins(2) {
                        bail!("the files machine does not find {drive}");
                    }
                }
                None if start.elapsed() > Duration::from_mins(10) => {
                    bail!("the files machine does not answer");
                }
                None => {}
            }
            thread::sleep(Duration::from_millis(500));
        }
    }

    /// Looks at the volume with `serial` now and then, and shows it to
    /// `each`, until it is gone or `each` has seen enough.
    pub fn watch(self, serial: &str, mut each: impl FnMut(&Listed) -> bool) {
        let mut missing = 0;
        // One that is being unlocked can be out of the list for a moment.
        while missing < 2 {
            thread::sleep(Duration::from_secs(2));
            match self.find(serial) {
                Some(Some(listed)) if !each(&listed) => return,
                Some(None) => missing += 1,
                _ => missing = 0,
            }
        }
    }
}
