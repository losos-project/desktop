//! The files machine, as the host reaches it.

use std::process::{Command, Stdio};
use std::time::Duration;

use losos_vm::Monitor;
use miette::{bail, IntoDiagnostic, Result, WrapErr};

use crate::Plug;

/// The running files machine.
#[derive(Debug, Clone, Copy)]
pub struct FilesMachine;

/// A line of the machine's list: a volume it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// What it is mounted as, or none if it could not be mounted.
    name: Option<String>,
    serial: String,
}

impl Listed {
    /// What it is mounted as, or none if it could not be mounted.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Reads `losos-filesd list`, whose lines are name, filesystem, size,
    /// device and serial.
    #[must_use]
    pub fn read(list: &str) -> Vec<Self> {
        list.lines()
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let name = fields.next().filter(|name| !name.is_empty());
                Some(Self {
                    name: name.map(str::to_owned),
                    serial: fields.nth(3)?.to_owned(),
                })
            })
            .collect()
    }
}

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
        Some(listed.into_iter().find(|one| one.serial == serial))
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
}
