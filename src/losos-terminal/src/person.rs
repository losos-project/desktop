//! Whose terminal it is.

use std::path::{Path, PathBuf};

use miette::{IntoDiagnostic, Result, miette};
use rustix::process::{getgid, getuid};

use crate::tool::Tool;

#[derive(Clone, Debug)]
pub struct Person {
    uid: u32,
    gid: u32,
    home: PathBuf,
    runtime: PathBuf,
}

impl Person {
    pub const fn uid(&self) -> u32 {
        self.uid
    }

    pub const fn gid(&self) -> u32 {
        self.gid
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// Where their programs keep sockets.
    pub fn runtime(&self) -> &Path {
        &self.runtime
    }

    /// Outside of the container. In it, its first program is user 0.
    pub fn new() -> Result<Self> {
        let folder = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .ok_or_else(|| miette!("{name} is not set"))
        };
        Ok(Self {
            uid: getuid().as_raw(),
            gid: getgid().as_raw(),
            home: folder("HOME")?,
            runtime: folder("XDG_RUNTIME_DIR")?,
        })
    }

    /// The same person, as the container's first program is told of them.
    pub fn told(uid: &str, gid: &str) -> Result<Self> {
        Ok(Self {
            uid: uid.parse().into_diagnostic()?,
            gid: gid.parse().into_diagnostic()?,
            ..Self::new()?
        })
    }

    /// Their line of `/etc/passwd`, which systemd may have elsewhere.
    pub fn line(&self) -> Result<String> {
        let output = Tool::Getent
            .command()?
            .args(["passwd", &self.uid.to_string()])
            .output()
            .into_diagnostic()?;
        let line = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if line.split(':').count() < 7 {
            return Err(miette!("nobody has the number {}", self.uid));
        }
        Ok(line)
    }
}
