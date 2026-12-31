//! The files machine, as the host reaches it.

use std::io::Write as _;
use std::os::fd::BorrowedFd;
use std::process::{Command, Stdio};
use std::time::Duration;

use losos_vm::{Image, Monitor};
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use tracing::{info, warn};

use crate::{Listed, Password, Plug};

/// The running files machine.
#[derive(Debug, Clone, Copy)]
pub struct FilesMachine;

impl FilesMachine {
    const fn name() -> &'static str {
        "sys-files"
    }

    fn call(args: &[&str]) -> Command {
        let mut call = Command::new("losos-vm-call");
        call.arg("call").args(args).stdin(Stdio::null());
        call
    }

    /// What it lists, or none while it does not answer.
    #[must_use]
    pub fn listed(self) -> Option<Vec<Listed>> {
        let answer = Self::call(&["files-list"]).output().ok()?;
        let list = String::from_utf8_lossy(&answer.stdout);
        answer.status.success().then(|| Listed::read(&list))
    }

    /// The one with `serial`, or none while it does not answer.
    #[must_use]
    pub fn find(self, serial: &str) -> Option<Option<Listed>> {
        let listed = self.listed()?;
        Some(listed.into_iter().find(|one| one.serial() == serial))
    }

    /// Unlocks the volume on what the machine calls `device`, and gives the
    /// name it is then mounted by.
    ///
    /// # Errors
    /// The password is wrong, or there are no files in it.
    pub fn unlock(self, device: &str, password: &Password) -> Result<String> {
        let mut asked = Self::call(&["files-unlock", device])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .into_diagnostic()
            .wrap_err("cannot run losos-vm-call")?;
        if let Some(mut to) = asked.stdin.take() {
            to.write_all(password.line()).into_diagnostic()?;
        }
        let said = asked.wait_with_output().into_diagnostic()?;
        let last = |said: &[u8]| {
            let said = String::from_utf8_lossy(said);
            said.lines().last().unwrap_or_default().trim().to_owned()
        };
        if said.status.success() {
            return Ok(last(&said.stdout));
        }
        Err(miette!("{}", last(&said.stderr)))
    }

    /// Lets go of every volume that somebody unlocked, so that the next
    /// person at the screen does not have it.
    pub fn lock(self) {
        let listed = self.listed().unwrap_or_default();
        for volume in listed.iter().filter(|one| one.is_unlocked()) {
            if let Some(Err(error)) = volume.name().map(|name| self.eject(name)) {
                warn!(%error, "still unlocked");
            }
        }
    }

    /// Has it write out what the volume `name` holds and let it go.
    ///
    /// # Errors
    /// It is in use, or the machine does not answer.
    pub fn eject(self, name: &str) -> Result<()> {
        let status = Self::call(&["files-eject", name])
            .status()
            .into_diagnostic()
            .wrap_err("cannot run losos-vm-call")?;
        if !status.success() {
            bail!("the files machine has not let go of {name}");
        }
        Ok(())
    }

    /// Runs what `losos-files` only passes on, for the person who asked.
    ///
    /// # Errors
    /// `losos-vm-call` cannot be run.
    pub fn pass_on(self, args: &[&str]) -> Result<std::process::ExitStatus> {
        Self::call(args)
            .status()
            .into_diagnostic()
            .wrap_err("cannot run losos-vm-call")
    }

    /// Plugs a drive in.
    ///
    /// # Errors
    /// The machine does not run, or does not take it.
    pub fn plug(self, plug: &Plug) -> Result<()> {
        // One started for this drive listens within moments.
        Monitor::soon(Self::name(), Duration::from_secs(20))
            .and_then(|mut monitor| monitor.plug_disk(&plug.disk()))
            .into_diagnostic()
            .wrap_err("cannot hand the drive to the files machine")
    }

    /// Takes it out again. One that is out already is no failure.
    ///
    /// # Errors
    /// The machine does not run, or does not let it go.
    pub fn unplug(self, plug: &Plug) -> Result<()> {
        Monitor::of(Self::name())
            .and_then(|mut monitor| monitor.unplug_disk(&plug.disk()))
            .into_diagnostic()
            .wrap_err("cannot take the drive from the files machine")
    }

    /// Has it let go of what the drive with `serial` has, for as long as
    /// that takes within reason.
    pub fn empty(self, serial: &str) {
        for _ in 0..5 {
            let listed = self.find(serial).flatten();
            let Some(name) = listed.as_ref().and_then(Listed::name) else {
                return;
            };
            if let Err(error) = self.eject(name) {
                warn!(serial, %error, "trying again");
            }
        }
    }

    /// Plugs in the image of a disc, open as `file`, under `serial`.
    ///
    /// # Errors
    /// As [`FilesMachine::plug`].
    pub fn insert(self, serial: &str, file: BorrowedFd) -> Result<()> {
        Monitor::soon(Self::name(), Duration::from_secs(20))
            .and_then(|mut monitor| monitor.insert_image(&Image::new(serial), file))
            .into_diagnostic()
            .wrap_err("cannot hand the disc to the files machine")
    }

    /// Takes that out again.
    pub fn take_out(self, serial: &str) {
        let out = Monitor::of(Self::name())
            .and_then(|mut monitor| monitor.take_out_image(&Image::new(serial)));
        if let Err(error) = out {
            // The machine has stopped, for one.
            info!(serial, %error, "not taken out");
        }
    }
}
