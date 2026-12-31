//! The person's half: asks for a drive, and waits for its folder.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime};

use miette::{miette, IntoDiagnostic, Result, WrapErr};

use crate::{Drive, Record, State};

/// A drive someone asked for.
#[derive(Debug)]
pub struct Opening {
    drive: Drive,
    record: Record,
}

impl Opening {
    /// Every drive that could be asked for: those that are not open yet.
    ///
    /// # Errors
    /// `lsblk` does not say what there is.
    pub fn offered() -> Result<Vec<Drive>> {
        let closed = |drive: &Drive| Record::of(drive.device()).is_ok_and(|r| !r.is_open());
        Ok(Drive::all()?.into_iter().filter(closed).collect())
    }

    /// The drive on `device`.
    ///
    /// # Errors
    /// It is no drive that can be opened.
    pub fn of(device: &str) -> Result<Self> {
        Ok(Self {
            record: Record::of(device)?,
            drive: Drive::on(device)?,
        })
    }

    /// Has its unit started, for which polkit asks an administrator's
    /// password, and gives the folder the person finds the drive at.
    ///
    /// # Errors
    /// Nobody allowed it, or it could not be opened.
    pub fn open(&self) -> Result<PathBuf> {
        let unit = format!("losos-files-drive@{}.service", self.drive.device());
        let now = SystemTime::now();
        let asked = Command::new("losos-system")
            .args(["start", &unit])
            .stderr(Stdio::piped())
            .output()
            .into_diagnostic()
            .wrap_err("cannot run losos-system")?;
        if let Some(State::Open(_, name)) = self.record.read() {
            return self.folder(&name);
        }
        let refused = || String::from_utf8_lossy(&asked.stderr).trim().to_owned();
        let why = self.record.failure(now).unwrap_or_else(refused);
        Err(miette!("{why}"))
    }

    /// Where losos-files-host mounts it, once it has.
    fn folder(&self, name: &str) -> Result<PathBuf> {
        let user = std::env::var_os("USER").ok_or_else(|| miette!("nobody is signed in"))?;
        let folder = Path::new("/run/media").join(user).join(name);
        for _ in 0..120 {
            if Self::is_mounted(&folder) {
                return Ok(folder);
            }
            thread::sleep(Duration::from_millis(500));
        }
        Err(miette!(
            "{} was opened, but not for this person",
            self.drive.name()
        ))
    }

    /// Whether something is mounted at `folder`, asked of the kernel's list
    /// and not of the folder, which waits for the machine.
    fn is_mounted(folder: &Path) -> bool {
        let at = folder
            .to_string_lossy()
            .replace('\\', "\\134")
            .replace(' ', "\\040");
        std::fs::read_to_string("/proc/self/mounts")
            .unwrap_or_default()
            .lines()
            .any(|line| line.split(' ').nth(1) == Some(&at))
    }
}
