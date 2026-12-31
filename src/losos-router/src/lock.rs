//! What says that a document is under way: a file for each, locked by the
//! Router that carries it, and touched when a change was seen.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use crate::{places::Places, system::System};

/// Held as long as the document is carried.
#[derive(Debug)]
pub struct Lock(File);

impl Lock {
    fn folder(places: &Places) -> PathBuf {
        places.router().join("carried")
    }

    /// How long after a change the system still counts as busy.
    const fn linger() -> Duration {
        Duration::from_secs(20)
    }

    /// The one of the document `number` in `system`, unless another Router
    /// has it.
    pub fn take(system: System, number: &str, places: &Places) -> io::Result<Option<Self>> {
        let folder = Self::folder(places);
        fs::create_dir_all(&folder)?;
        let lock = File::create(folder.join(format!("{}-{number}", system.key())))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self(lock))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(why)) => Err(why),
        }
    }

    pub fn touch(&self) {
        // The runtime folder is in memory, where this does not fail.
        let _ = self.0.set_modified(SystemTime::now());
    }

    /// Has the system count as busy for as long as this is held.
    pub fn stay(&self) {
        let later = SystemTime::now() + Duration::from_hours(24);
        let _ = self.0.set_modified(later);
    }

    /// Whether a saved document is on its way back from `system`.
    pub fn is_busy(system: System, places: &Places) -> bool {
        let of_system = format!("{}-", system.key());
        let locks = fs::read_dir(Self::folder(places)).into_iter().flatten();
        locks.flatten().any(|lock| {
            let touched = lock.metadata().and_then(|about| about.modified());
            let is_new = touched.is_ok_and(|at| {
                let past = at.elapsed().unwrap_or_default();
                past < Self::linger()
            });
            let is_held = || {
                let lock = File::open(lock.path());
                lock.is_ok_and(|lock| matches!(lock.try_lock(), Err(TryLockError::WouldBlock)))
            };
            let name = lock.file_name();
            name.to_string_lossy().starts_with(&of_system) && is_new && is_held()
        })
    }
}

#[cfg(test)]
mod tests;
