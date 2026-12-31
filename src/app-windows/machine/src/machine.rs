//! The machine as this side sees it: the sockets its unit keeps.

use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use crate::Call;

/// A person's machine, whether or not it is on.
#[derive(Clone, Debug)]
pub struct Machine {
    name: String,
    unit: String,
    sockets: PathBuf,
}

impl Machine {
    /// The machine that people call `name`, which `unit` of whoever runs this
    /// is, with its sockets in `sockets`.
    #[must_use]
    pub fn new(name: &str, unit: &str, sockets: &Path) -> Self {
        Self {
            name: name.to_owned(),
            unit: unit.to_owned(),
            sockets: sockets.to_owned(),
        }
    }

    /// How long to let it be before asking again.
    const fn pause() -> Duration {
        Duration::from_millis(500)
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where vhost-device-vsock takes connections into the machine.
    #[must_use]
    pub fn door(&self) -> PathBuf {
        self.sockets.join("vsock")
    }

    /// Where it hands over what the machine connects to `port` here.
    #[must_use]
    pub fn port(&self, port: u32) -> PathBuf {
        self.sockets.join(format!("vsock_{port}"))
    }

    /// Whether its app server takes a connection.
    #[must_use]
    pub fn answers(&self) -> bool {
        Call::to(self).is_ok()
    }

    /// Waits for its app server.
    ///
    /// # Errors
    /// If the machine goes off, or is not there once `patience` is over.
    pub fn wait(&self, patience: Duration) -> io::Result<Call> {
        let began = Instant::now();
        loop {
            match Call::to(self) {
                Ok(call) => return Ok(call),
                Err(why) if began.elapsed() > patience => return Err(why),
                Err(_) if !self.is_on() => {
                    return Err(io::Error::other(format!("{} is not running", self.name)));
                }
                Err(_) => thread::sleep(Self::pause()),
            }
        }
    }

    fn is_on(&self) -> bool {
        Command::new("systemctl")
            .args(["--user", "--quiet", "is-active", &self.unit])
            .status()
            .is_ok_and(|status| status.success())
    }
}
