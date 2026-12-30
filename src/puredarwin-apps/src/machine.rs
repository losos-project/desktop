//! The machine as this side sees it: the sockets its unit keeps.

use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use crate::Call;

/// A person's `PureDarwin`, whether or not it is on.
#[derive(Clone, Debug)]
pub struct Machine {
    sockets: PathBuf,
}

impl Machine {
    const UNIT: &str = "puredarwin.service";
    /// How long to let it be before asking again.
    const PAUSE: Duration = Duration::from_millis(500);

    /// The one of whoever runs this.
    #[must_use]
    pub fn mine() -> Self {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
        Self::at(&Path::new(&runtime).join("puredarwin"))
    }

    /// The one with its sockets in `folder`.
    #[must_use]
    pub fn at(folder: &Path) -> Self {
        Self {
            sockets: folder.to_owned(),
        }
    }

    /// Where vhost-device-vsock takes connections into the machine.
    #[must_use]
    pub fn door(&self) -> PathBuf {
        self.sockets.join("vsock")
    }

    /// Where it hands over what the machine connects to `port` here.
    #[must_use]
    pub fn window(&self, port: u32) -> PathBuf {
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
                Err(_) if !Self::is_on() => {
                    return Err(io::Error::other("PureDarwin is not running"));
                }
                Err(_) => thread::sleep(Self::PAUSE),
            }
        }
    }

    fn is_on() -> bool {
        Command::new("systemctl")
            .args(["--user", "--quiet", "is-active", Self::UNIT])
            .status()
            .is_ok_and(|status| status.success())
    }
}
