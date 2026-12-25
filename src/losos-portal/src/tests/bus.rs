//! A session bus of a test's own.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use zbus::blocking::{connection::Builder, Connection};

/// Tells the buses of one test run apart.
static BUSES: AtomicU32 = AtomicU32::new(0);

/// A `dbus-daemon`, stopped when this is dropped.
pub(crate) struct Bus {
    daemon: Child,
    address: String,
}

impl Bus {
    /// Starts one, or `None` where there is no `dbus-daemon`, and the test is
    /// skipped.
    pub(crate) fn start() -> Option<Bus> {
        let socket = std::env::temp_dir().join(format!(
            "losos-portal-bus-{}-{}",
            std::process::id(),
            BUSES.fetch_add(1, Ordering::Relaxed)
        ));
        let started = Self::config().and_then(|config| {
            Command::new("dbus-daemon")
                .args(["--nofork", "--print-address"])
                .arg(format!("--config-file={}", config.display()))
                .arg(format!("--address=unix:path={}", socket.display()))
                .stdout(Stdio::piped())
                .spawn()
                .ok()
        });
        let Some(mut daemon) = started else {
            eprintln!("no dbus-daemon; skipped");
            return None;
        };
        let mut line = String::new();
        BufReader::new(daemon.stdout.take()?)
            .read_line(&mut line)
            .ok()?;
        // A bus with no `guid`, which zbus would otherwise check, as it may.
        let address = line.trim().split(",guid=").next()?.to_owned();
        Some(Bus { daemon, address })
    }

    /// The session bus's own configuration, beside the daemon in its
    /// package: a build sandbox has no /etc/dbus-1.
    fn config() -> Option<PathBuf> {
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|dir| dir.join("../share/dbus-1/session.conf"))
            .find(|config| config.exists())
    }

    pub(crate) fn connect(&self) -> Connection {
        Builder::address(self.address.as_str())
            .unwrap()
            .build()
            .unwrap()
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}
