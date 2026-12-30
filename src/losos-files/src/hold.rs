//! Root's half: a drive is in the files machine for as long as its unit runs.

use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use rustix::fs::{Mode, OFlags};
use tracing::{info, warn};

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
        let drive = Drive::on(device)?;
        let path = Self::node(device);
        let flags = OFlags::RDONLY | OFlags::EXCL | OFlags::CLOEXEC;
        let alone = rustix::fs::open(&path, flags, Mode::empty())
            .into_diagnostic()
            .wrap_err_with(|| format!("{} is in use", drive.name()))?;
        let plug = Plug::new(&drive, Self::number(device)?)?;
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

    fn number(device: &str) -> Result<u64> {
        let node = std::fs::metadata(Self::node(device)).into_diagnostic()?;
        Ok(node.rdev())
    }

    /// Hands it over, says so to systemd once it is mounted, and returns when
    /// it was ejected or pulled out.
    ///
    /// # Errors
    /// The machine does not take it, or cannot mount it.
    pub fn keep(&self) -> Result<()> {
        let opened = self.open();
        if let Err(why) = &opened {
            self.record.write(&State::Failed(why.to_string()))?;
        }
        let name = opened?;
        info!(device = self.drive.device(), name, "opened");
        if let Some(socket) = std::env::var_os("NOTIFY_SOCKET") {
            UnixDatagram::unbound()
                .and_then(|to| to.send_to(b"READY=1", socket))
                .into_diagnostic()
                .wrap_err("cannot tell systemd")?;
        }
        let there = Path::new("/sys/class/block").join(self.drive.device());
        while there.exists() && self.machine.find(self.plug.serial()) != Some(None) {
            thread::sleep(Duration::from_secs(2));
        }
        Ok(())
    }

    fn open(&self) -> Result<String> {
        self.record.write(&State::Opening(self.plug.clone()))?;
        self.machine.plug(&self.plug)?;
        let name = self.mounted()?;
        self.record
            .write(&State::Open(self.plug.clone(), name.clone()))?;
        Ok(name)
    }

    /// Waits for the machine to mount it, and says under which name. The
    /// machine may only just have been started for it.
    fn mounted(&self) -> Result<String> {
        let (start, mut answered) = (Instant::now(), None);
        loop {
            if let Some(found) = self.machine.find(self.plug.serial()) {
                if let Some(listed) = found {
                    return listed
                        .name()
                        .map(str::to_owned)
                        .ok_or_else(|| miette!("{} cannot be read", self.drive.name()));
                }
                let since: &mut Instant = answered.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_mins(2) {
                    bail!("the files machine does not find {}", self.drive.name());
                }
            } else if start.elapsed() > Duration::from_mins(10) {
                bail!("the files machine does not answer");
            }
            thread::sleep(Duration::from_millis(500));
        }
    }

    /// Takes the drive on `device` from the machine, whatever became of the
    /// program that held it. What was written to it is on it after this.
    ///
    /// # Errors
    /// `device` is no device's name, or its record cannot be removed.
    pub fn release(device: &str) -> Result<()> {
        let record = Record::of(device)?;
        let (Some(State::Opening(plug) | State::Open(plug, _)), machine) =
            (record.read(), FilesMachine)
        else {
            return Ok(());
        };
        for _ in 0..5 {
            let listed = machine.find(plug.serial()).flatten();
            let Some(name) = listed.as_ref().and_then(Listed::name) else {
                break;
            };
            if let Err(error) = machine.eject(name) {
                warn!(device, %error, "trying again");
            }
        }
        if let Err(error) = machine.unplug(&plug) {
            // The machine has stopped, for one.
            info!(device, %error, "not unplugged");
        }
        record.remove()
    }
}
