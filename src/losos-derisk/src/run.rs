//! Starts one of derisk's programs, from the copy in use.

use std::ffi::OsString;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant};

use miette::{IntoDiagnostic, Result, WrapErr};
use tracing::warn;

use crate::crashes::Crashes;
use crate::place::Place;

/// A program of derisk's package, and its arguments.
#[derive(Debug)]
pub struct Run {
    image: PathBuf,
    program: PathBuf,
    arguments: Vec<OsString>,
    watch: bool,
    even_root: bool,
}

/// What to do after the Flatpak's program ended.
#[derive(Debug, Eq, PartialEq)]
enum Next {
    /// End as it did.
    End,
    /// End as it did, and use the image's copy from the person's next login.
    EndAndNote,
    /// Start the image's copy in its place, now and from then on.
    Replace,
}

impl Run {
    pub fn new(image: PathBuf, program: OsString, arguments: Vec<OsString>) -> Self {
        Self {
            image,
            program: program.into(),
            arguments,
            watch: false,
            even_root: false,
        }
    }

    /// Stay while the Flatpak's program runs, and start the image's copy when
    /// it ends at once.
    pub const fn watched(mut self, watch: bool) -> Self {
        self.watch = watch;
        self
    }

    /// Start from the Flatpak as root too.
    pub const fn even_root(mut self, even_root: bool) -> Self {
        self.even_root = even_root;
        self
    }

    /// Does not return where the program could take this one's place.
    pub fn start(&self, place: &Place) -> Result<()> {
        let crashes = Crashes::of_person();
        let is_root = rustix::process::geteuid().is_root();
        let version = place
            .used()
            .filter(|version| (self.even_root || !is_root) && !crashes.has(version));
        let Some(version) = version else {
            return self.image();
        };
        let mut flatpak = self.command(place.program(&self.program));
        if !self.watch {
            let why = flatpak.exec();
            warn!(%why, "derisk's Flatpak did not start");
            return self.image();
        }
        let since = Instant::now();
        let Ok(status) = flatpak.status() else {
            return self.image();
        };
        // Its first connection removes the login screen's socket.
        let greeter = std::env::var_os("GREETD_SOCK");
        let unseen = greeter.is_some_and(|socket| Path::new(&socket).exists());
        let next = Next::after(status, since.elapsed(), unseen);
        if next != Next::End {
            warn!(version, %status, "derisk's Flatpak failed");
            crashes.add(&version);
        }
        if next == Next::Replace {
            return self.image();
        }
        let code = status.code();
        std::process::exit(code.unwrap_or_else(|| 128 + status.signal().unwrap_or_default()));
    }

    fn command(&self, program: PathBuf) -> Command {
        let mut command = Command::new(program);
        command.args(&self.arguments);
        command
    }

    fn image(&self) -> Result<()> {
        let program = self.image.join("bin").join(&self.program);
        let why = self.command(program).exec();
        Err(why)
            .into_diagnostic()
            .wrap_err("cannot start the image's copy of derisk")
    }
}

impl Next {
    /// `unseen` is a login screen that never showed: its compositor can end
    /// well although the program that draws in it did not start.
    fn after(status: ExitStatus, lasted: Duration, unseen: bool) -> Self {
        // SIGHUP, SIGINT, SIGKILL and SIGTERM: somebody ended it.
        let is_ended = matches!(status.signal(), Some(1 | 2 | 9 | 15));
        // A Rust program that panics ends with 101.
        let is_crash = !is_ended && status.signal().is_some() || status.code() == Some(101);
        let is_failure = !is_ended && !status.success();
        if (is_failure && lasted < Duration::from_secs(20)) || (unseen && !is_ended) {
            Self::Replace
        } else if is_crash {
            Self::EndAndNote
        } else {
            Self::End
        }
    }
}

#[cfg(test)]
mod tests;
