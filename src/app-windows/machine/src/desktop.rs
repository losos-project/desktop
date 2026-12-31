//! The machine's apps as this desktop's own.

use std::{io, path::Path, thread, time::Duration};

use app_windows_entries::{self as entries, Places};
use app_windows_protocol::AppInfo;

use crate::{Files, Machine, Windows};

/// What this desktop shows of a machine.
#[derive(Clone, Debug)]
pub struct Desktop {
    machine: Machine,
    /// What the ids of its apps start with here, and their entries' files.
    prefix: String,
    /// The program that opens an app, with `open` and its id after it.
    command: [String; 1],
}

impl Desktop {
    #[must_use]
    pub fn new(machine: Machine, prefix: &str, command: &str) -> Self {
        Self {
            machine,
            prefix: prefix.to_owned(),
            command: [command.to_owned()],
        }
    }

    /// An app installed meanwhile is in the app grid this much later.
    const fn again() -> Duration {
        Duration::from_secs(30)
    }

    /// How long a machine may take to start: without KVM, minutes.
    const fn patience() -> Duration {
        Duration::from_mins(10)
    }

    /// Keeps the app grid's entries until the machine is off, over as many
    /// connections as it takes.
    ///
    /// # Errors
    /// Once the machine is off, or if the entries cannot be written.
    pub fn watch(&self) -> io::Result<()> {
        loop {
            let mut call = self.machine.wait(Duration::MAX)?;
            while let Ok(apps) = call.apps() {
                self.list(&apps)?;
                thread::sleep(Self::again());
            }
        }
    }

    /// Opens an app, with a file of the machine's if there is one, and shows its windows until it ends.
    ///
    /// # Errors
    /// If the machine is not on, or cannot start the app.
    pub fn open(&self, id: &str, file: Option<&str>) -> io::Result<()> {
        let call = self.machine.wait(Self::patience())?;
        let app = entries::app_id(&self.prefix, id);
        let windows = Windows::show(&self.machine, &app)?;
        call.run(id, file, windows.port())
    }

    /// Passes the machine's files on to whatever started this program.
    ///
    /// # Errors
    /// If the machine is not on, or the connection breaks.
    pub fn files(&self) -> io::Result<()> {
        Files::pass(&self.machine.wait(Self::patience())?.files()?)
    }

    /// Installs a package there. Its apps are in the app grid after that.
    ///
    /// # Errors
    /// If the machine is not on, or did not install it.
    pub fn install(&self, package: &Path) -> io::Result<()> {
        let mut call = self.machine.wait(Self::patience())?;
        call.install(package)?;
        let apps = call.apps()?;
        self.list(&apps)
    }

    fn list(&self, apps: &[AppInfo]) -> io::Result<()> {
        let places = Places::of_this_user().map_err(io::Error::other)?;
        let name = self.machine.name();
        entries::sync(&places, &self.prefix, name, &self.command, apps)
            .map_err(io::Error::other)?;
        Ok(())
    }
}
