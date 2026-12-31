//! Root's half: a drive is in the files machine for as long as its unit runs.

use std::os::fd::OwnedFd;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use miette::{miette, IntoDiagnostic, Result, WrapErr};
use rustix::fs::{Mode, OFlags};
use tracing::info;

use crate::{Drive, FilesMachine, Listed, Plug, Record, State};

/// A drive held for the files machine.
#[derive(Debug)]
pub struct Hold {
    drive: Drive,
    machine: FilesMachine,
    record: Record,
    plug: Plug,
    /// Open for this program alone: as long as it is, the kernel mounts the
    /// drive nowhere on the host, which would ruin it.
    _alone: OwnedFd,
}

impl Hold {
    /// Takes the drive on `device`, for the machine to have it.
    ///
    /// # Errors
    /// It is no drive that can be opened, or something on the host has it.
    pub fn take(device: &str) -> Result<Self> {
        let record = Record::of(device)?;
        record.retry()?;
        let drive = Drive::on(device)?;
        let path = Self::node(device);
        let flags = OFlags::RDONLY | OFlags::EXCL | OFlags::CLOEXEC;
        let alone = rustix::fs::open(&path, flags, Mode::empty())
            .into_diagnostic()
            .wrap_err_with(|| format!("{} is in use", drive.name()))?;
        let plug = Plug::new(&drive)?;
        Ok(Self {
            drive,
            machine: FilesMachine,
            record,
            plug,
            _alone: alone,
        })
    }

    fn node(device: &str) -> PathBuf {
        Path::new("/dev").join(device)
    }

    /// Hands it over, says so to systemd once it is mounted or waits for its
    /// password, and returns when it was ejected or pulled out.
    ///
    /// # Errors
    /// The machine does not take it, or cannot mount it.
    pub fn keep(&self) -> Result<()> {
        let opened = self.open();
        if let Err(why) = &opened {
            self.record.fail(&why.to_string())?;
        }
        opened?;
        if let Some(socket) = std::env::var_os("NOTIFY_SOCKET") {
            UnixDatagram::unbound()
                .and_then(|to| to.send_to(b"READY=1", socket))
                .into_diagnostic()
                .wrap_err("cannot tell systemd")?;
        }
        let there = Path::new("/sys/class/block").join(self.drive.device());
        let since = Instant::now();
        self.machine.watch(self.plug.serial(), |listed| {
            let is_forgotten = listed.is_locked() && since.elapsed() > Self::patience();
            there.exists() && !is_forgotten && self.unlocked(listed).is_ok()
        });
        Ok(())
    }

    /// How long an encrypted drive waits in the machine for its password.
    const fn patience() -> Duration {
        Duration::from_mins(10)
    }

    fn open(&self) -> Result<()> {
        self.record.write(&State::Opening(self.plug.clone()))?;
        self.machine.plug(&self.plug)?;
        let drive = self.drive.name();
        let listed = self.machine.wait_for(self.plug.serial(), &drive)?;
        if listed.is_locked() {
            info!(device = self.drive.device(), "waits for its password");
            return self.record.write(&State::Locked(self.plug.clone()));
        }
        let name = listed.name();
        self.opened(name.ok_or_else(|| miette!("{drive} cannot be read"))?)
    }

    fn opened(&self, name: &str) -> Result<()> {
        info!(device = self.drive.device(), name, "opened");
        let state = State::Open(self.plug.clone(), name.to_owned());
        self.record.write(&state)
    }

    /// Says that it is open once somebody has given its password.
    fn unlocked(&self, listed: &Listed) -> Result<()> {
        match (self.record.read(), listed.name()) {
            (Some(State::Locked(_)), Some(name)) => self.opened(name),
            _ => Ok(()),
        }
    }

    /// Takes the drive on `device` from the machine, whatever became of the
    /// program that held it. What was written to it is on it after this.
    ///
    /// # Errors
    /// `device` is no device's name, or its record cannot be removed.
    pub fn release(device: &str) -> Result<()> {
        let record = Record::of(device)?;
        let (Some(state), machine) = (record.read(), FilesMachine) else {
            return Ok(());
        };
        let plug = state.plug();
        machine.empty(plug.serial());
        if let Err(error) = machine.unplug(plug) {
            // The machine has stopped, for one.
            info!(device, %error, "not unplugged");
        }
        record.remove()
    }
}
