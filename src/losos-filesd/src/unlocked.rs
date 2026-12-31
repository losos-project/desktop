//! Encrypted volumes that somebody unlocked. The kernel has a device for
//! what is in each, and that is mounted as any other volume is.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use losos_filesd::{Lock, VolumeList, VOLUMES};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};

/// An encrypted volume that is unlocked, by the device it is on.
pub struct Unlocked(String);

impl Unlocked {
    /// The one whose files the device `device` has, if it is such a device.
    pub fn of(device: &str) -> Option<Self> {
        Self::at(&Path::new("/sys/class/block").join(device))
    }

    fn at(sys: &Path) -> Option<Self> {
        let name = std::fs::read_to_string(sys.join("dm/name")).ok()?;
        Some(Self(name.trim().strip_prefix("unlocked-")?.to_owned()))
    }

    /// The device that it is on, which has it encrypted.
    pub fn encrypted(&self) -> &str {
        &self.0
    }

    fn name(&self) -> String {
        format!("unlocked-{}", self.0)
    }

    /// Whether the device at `sys` is one to look at: neither an encrypted
    /// one that is unlocked, nor what was in one that is gone, nor what
    /// cryptsetup makes for a moment to read a key.
    pub fn is_shown(sys: &Path) -> bool {
        if sys.join("dm").exists() {
            let of = |unlocked: Self| Path::new("/sys/class/block").join(unlocked.0).exists();
            return Self::at(sys).is_some_and(of);
        }
        // The device over it is there before it can be read.
        let is_ready = |holder: std::fs::DirEntry| {
            let size = std::fs::read_to_string(holder.path().join("size"));
            Self::at(&holder.path()).is_some() && size.is_ok_and(|size| size.trim() != "0")
        };
        let mut holders = std::fs::read_dir(sys.join("holders"))
            .into_iter()
            .flatten()
            .flatten();
        !holders.any(is_ready)
    }

    /// Unlocks the volume on `device` with the password on standard input,
    /// and gives the name that it is mounted by.
    ///
    /// # Errors
    /// It is not encrypted, the password is wrong, or it holds no files.
    pub fn unlock(device: &str) -> Result<String> {
        let list = || VolumeList::read(std::fs::read_to_string(VOLUMES).unwrap_or_default());
        let lock = list()
            .on(device)
            .and_then(|(fstype, _)| Lock::of(fstype))
            .ok_or_else(|| miette!("{device} is not encrypted"))?;
        let unlocked = Self(device.to_owned());
        let asked = Command::new("cryptsetup")
            .args(["open", "--type", lock.kind()])
            .args([&format!("/dev/{device}"), &unlocked.name()])
            // Nothing here answers for udev, which would make its nodes.
            .env("DM_DISABLE_UDEV", "1")
            .stdin(Stdio::inherit())
            .output()
            .into_diagnostic()
            .wrap_err("cannot run cryptsetup")?;
        match asked.status.code() {
            Some(0) => {}
            Some(2) => {
                bail!("The password is wrong");
            }
            None => {
                bail!("The files machine has too little memory to unlock it");
            }
            _ => {
                bail!("{}", String::from_utf8_lossy(&asked.stderr).trim());
            }
        }
        // The daemon looks at it within moments.
        let start = Instant::now();
        while start.elapsed() < Duration::from_mins(2) {
            let (list, on) = (list(), unlocked.device().unwrap_or_default());
            match list.on(&on) {
                Some((_, Some(name))) => return Ok(name.to_owned()),
                Some((_, None)) => break,
                None => {}
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        unlocked.lock();
        bail!("It holds no files that can be read here");
    }

    /// The device that has its files.
    fn device(&self) -> Option<String> {
        std::fs::read_dir("/sys/class/block")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .find(|device| Self::of(device).is_some_and(|one| one.0 == self.0))
    }

    /// Locks it again, once nothing uses it any more.
    pub fn lock(&self) {
        crate::run("cryptsetup", &["close", "--deferred", &self.name()]);
    }
}
