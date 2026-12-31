//! A system that sleeps (docs/guest-sleep.md): its processes are frozen and
//! its memory is in swap. `losos-guest-sleep` puts it there. Whatever uses a
//! system wakes it with [`Sleep::hold`], and whatever asks it something first
//! sees with [`Sleep::look`] that it can answer.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use crate::cgroup::Cgroup;

/// The sleep of one system, by its name to programs.
#[derive(Clone, Debug)]
pub struct Sleep {
    folder: PathBuf,
    key: String,
}

/// A system that stays awake for as long as a program keeps this.
#[derive(Debug)]
pub struct Hold(File);

/// A system that is awake, and stays so while it is asked something.
#[derive(Debug)]
pub struct Look {
    /// None where this PC's folder for running programs cannot be written
    /// to, and nothing ever sleeps.
    _asked: Option<File>,
}

impl Hold {
    /// The file whose lock it is, for a program that takes this one's place.
    #[must_use]
    pub const fn file(&self) -> &File {
        &self.0
    }
}

impl Sleep {
    /// `key` is what its app support and its apps' ids start with, such as
    /// `windows`.
    #[must_use]
    pub fn of(key: &str) -> Self {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/run/user".into());
        Self::within(&Path::new(&runtime).join("losos-guest-sleep"), key)
    }

    /// The same with its files in `folder`.
    #[must_use]
    pub fn within(folder: &Path, key: &str) -> Self {
        Self {
            folder: folder.to_owned(),
            key: key.to_owned(),
        }
    }

    /// Wakes the system, and keeps it awake until what this returns is gone.
    ///
    /// # Errors
    /// If this PC's folder for running programs cannot be written to.
    pub fn hold(&self) -> io::Result<Hold> {
        let file = self.file("used")?;
        file.lock_shared()?;
        self.wake()?;
        Ok(Hold(file))
    }

    /// Keeps the system from falling asleep while it is asked something, or
    /// nothing if it sleeps. Unlike [`Sleep::hold`], this is no use of it.
    #[must_use]
    pub fn look(&self) -> Option<Look> {
        let file = self.file("asked").ok();
        let asked = file.filter(|file| file.lock_shared().is_ok());
        (!self.is_asleep()).then_some(Look { _asked: asked })
    }

    #[must_use]
    pub fn is_asleep(&self) -> bool {
        self.sleeper().is_some_and(|cgroup| cgroup.is_frozen())
    }

    /// Lets the system go on. One that is awake stays as it is.
    ///
    /// # Errors
    /// If the kernel refuses.
    pub fn wake(&self) -> io::Result<()> {
        let Some(cgroup) = self.sleeper() else {
            return Ok(());
        };
        if cgroup.is_there() {
            cgroup.thaw()?;
        }
        match fs::remove_file(self.path("asleep")) {
            // Somebody else woke it at the same time.
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }

    /// The right to put the system to sleep or to stop it, which nobody has
    /// while it is held.
    #[must_use]
    pub fn unused(&self) -> Option<Hold> {
        let file = self.file("used").ok()?;
        file.try_lock().ok()?;
        Some(Hold(file))
    }

    /// Freezes the system, whose processes are all in `cgroup`. Its memory
    /// is the caller's to push out.
    ///
    /// # Errors
    /// If the kernel refuses, or where it sleeps cannot be noted.
    pub fn fall_asleep(&self, _unused: &Hold, cgroup: &Cgroup) -> io::Result<()> {
        let asked = self.file("asked")?;
        asked.lock()?;
        // Noted first: whoever finds it frozen can wake it.
        fs::write(
            self.path("asleep"),
            cgroup.path().as_os_str().as_encoded_bytes(),
        )?;
        cgroup.freeze()
    }

    fn sleeper(&self) -> Option<Cgroup> {
        let path = fs::read_to_string(self.path("asleep")).ok()?;
        Some(Cgroup::at(Path::new(&path)))
    }

    fn path(&self, what: &str) -> PathBuf {
        self.folder.join(format!("{}.{what}", self.key))
    }

    fn file(&self, what: &str) -> io::Result<File> {
        fs::create_dir_all(&self.folder)?;
        File::options()
            .create(true)
            .append(true)
            .open(self.path(what))
    }
}

#[cfg(test)]
mod tests;
