//! The container's first program.

use std::io::{Read, Write};
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};

use miette::{Context, IntoDiagnostic, Result, bail};

use crate::config::Config;
use crate::home::Home;
use crate::keeper::Keeper;
use crate::mounts::Mounts;
use crate::person::Person;
use crate::place::{Folder, Place};
use crate::tool::Tool;

/// It is root in the container's user namespace, which owns the mounts and
/// the network. The shells are in one below it, as the person, and have no
/// rights over either.
#[derive(Debug)]
pub struct Inside {
    config: Config,
    person: Person,
    /// This program. Linux has no whole path for it once the computer's
    /// mounts are gone, so it is asked for before.
    program: PathBuf,
}

impl Inside {
    /// `inside <uid> <gid>`.
    pub fn new(config: Config) -> Result<Self> {
        let words: Vec<_> = std::env::args().skip(2).collect();
        let [uid, gid] = words.as_slice() else {
            bail!("usage: losos-terminal inside <uid> <gid>");
        };
        Ok(Self {
            config,
            person: Person::told(uid, gid)?,
            program: std::env::current_exe().into_diagnostic()?,
        })
    }

    pub fn main(&self) -> Result<ExitCode> {
        let folder = Folder::of(&self.person);
        // The number the computer has for this program, while its /proc is
        // here to say it.
        let number = std::fs::read_link("/proc/self").into_diagnostic()?;
        let mut start = UnixStream::connect(folder.start()).into_diagnostic()?;
        writeln!(start, "{}", number.display()).into_diagnostic()?;

        let home = Home::new(self.person.home(), self.config.shared());
        let commands = self.commands();
        let mounts = Mounts::begin(&folder)?;
        mounts.system()?;
        mounts.kernel()?;
        mounts.person(&self.person, &home, &folder)?;
        mounts.enter()?;
        self.link(&commands)?;
        // The network is there.
        start.read_exact(&mut [0]).into_diagnostic()?;
        let holder = self.hold()?;
        writeln!(start, "{}", holder.id()).into_diagnostic()?;
        Ok(Keeper::new(holder.id(), start).keep())
    }

    /// The commands that this computer has, as long as its files are here.
    fn commands(&self) -> Vec<&str> {
        let programs = self.config.programs().iter();
        let there = programs.filter(|(_, program)| program.path().exists());
        there.map(|(name, _)| name.as_str()).collect()
    }

    fn link(&self, commands: &[&str]) -> Result<()> {
        for name in commands {
            symlink(&self.program, Path::new(Place::Commands.path()).join(name))
                .into_diagnostic()?;
        }
        Ok(())
    }

    /// Starts what keeps the shells' user namespace, and their windows.
    fn hold(&self) -> Result<Child> {
        let mut holder = Command::new(self.config.tools().join("unshare"));
        holder
            .arg("--user")
            .arg(format!("--map-user={}", self.person.uid()))
            .arg(format!("--map-group={}", self.person.gid()))
            .arg("--");
        if Path::new(Place::Windows.path()).exists() {
            holder
                .arg(Tool::Waypipe.path()?)
                .args(["--no-gpu", "--socket", Place::Windows.path()])
                .args(["--display", Self::display(), "server", "--"]);
        }
        holder
            .arg(&self.program)
            .arg("hold")
            .spawn()
            .into_diagnostic()
            .wrap_err("starting the first program")
    }

    /// The Wayland display that programs in the container find.
    pub const fn display() -> &'static str {
        "wayland-0"
    }
}
