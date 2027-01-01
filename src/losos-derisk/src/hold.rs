//! The service that has the Flatpak's files at /app while the computer runs.

use std::fs::{self, File};
use std::os::unix::net::UnixDatagram;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use miette::{IntoDiagnostic, Result, WrapErr, ensure, miette};
use rustix::mount::{MountFlags, UnmountFlags, mount_bind, mount_remount, unmount};
use tracing::info;

use crate::copy::Copy;
use crate::place::Place;
use crate::version::Version;

/// What the Flatpak has to be at least as new as.
#[derive(Debug)]
pub struct Hold {
    image: PathBuf,
    glibc: Version,
}

impl Hold {
    pub const fn new(image: PathBuf, glibc: Version) -> Self {
        Self { image, glibc }
    }

    /// Puts the Flatpak in use, if there is one that works, says so to
    /// systemd, and stays for as long as it is there. Without one it returns
    /// at once, and everything starts from the image's copy.
    pub fn keep(&self, place: &Place) -> Result<()> {
        let taken = if place.is_mounted() {
            // This service ended and started again. What runs from there goes
            // on, so it only needs its lock back.
            Copy::lock(&place.app())
        } else {
            self.take(place)
        };
        if let Err(why) = &taken {
            info!("derisk starts from the image's copy: {why}");
        }
        Self::ready()?;
        let Ok(_lock) = taken else {
            return Ok(());
        };
        loop {
            std::thread::park();
        }
    }

    fn take(&self, place: &Place) -> Result<File> {
        fs::create_dir_all(place.app())
            .and_then(|()| fs::create_dir_all(place.run()))
            .into_diagnostic()?;
        let files = place.checked();
        let copy = Copy::new(files.ok_or_else(|| miette!("no Flatpak of it is installed"))?)?;
        copy.check(place, &self.image, &self.glibc)?;
        let lock = Copy::lock(copy.files())?;
        Self::mount(copy.files(), &place.app())?;
        if let Err(why) = Self::try_out(place) {
            unmount(place.app(), UnmountFlags::DETACH).into_diagnostic()?;
            return Err(why);
        }
        place.use_version(copy.version())?;
        info!(version = copy.version(), "derisk starts from its Flatpak");
        Ok(lock)
    }

    /// Nothing may change the files there, nor get another's rights from them.
    fn mount(files: &Path, app: &Path) -> Result<()> {
        let flags = MountFlags::BIND | MountFlags::RDONLY | MountFlags::NOSUID | MountFlags::NODEV;
        mount_bind(files, app)
            .and_then(|()| mount_remount(app, flags, c""))
            .into_diagnostic()
            .wrap_err("cannot mount it")
    }

    /// Whether its main program runs here at all, as the account without
    /// rights.
    fn try_out(place: &Place) -> Result<()> {
        let nobody = 65534;
        let mut help = Command::new(place.program(Path::new("derisk")))
            .arg("help")
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .gid(nobody)
            .uid(nobody)
            .spawn()
            .into_diagnostic()
            .wrap_err("it does not start")?;
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(30) {
            if let Some(status) = help.try_wait().into_diagnostic()? {
                ensure!(status.success(), "it does not work here: {status}");
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        help.kill().into_diagnostic()?;
        help.wait().into_diagnostic()?;
        Err(miette!("it does not answer"))
    }

    fn ready() -> Result<()> {
        let Some(socket) = std::env::var_os("NOTIFY_SOCKET") else {
            return Ok(());
        };
        UnixDatagram::unbound()
            .and_then(|to| to.send_to(b"READY=1", socket))
            .map(drop)
            .into_diagnostic()
            .wrap_err("cannot tell systemd")
    }
}
