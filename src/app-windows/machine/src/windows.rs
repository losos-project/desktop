//! An app's windows on the desktop.

use std::{
    fs, io,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::Machine;

/// `waypipe client`, which turns what the app draws in the machine back into
/// Wayland windows. The compositor gives it a socket of the app's own
/// (`wp_security_context_v1`), so the desktop knows the windows as that app's
/// and keeps from them what it keeps from any sandboxed app.
#[derive(Debug)]
pub struct Windows {
    waypipe: Child,
    socket: PathBuf,
    port: u32,
}

impl Windows {
    /// Added to this process's ID, which no other has while it runs, for a
    /// port of its own above the ones machines use for anything else.
    const fn ports() -> u32 {
        0x1_0000
    }

    /// How long waypipe may take to listen on a very busy PC. One that ended
    /// is noticed at once.
    const fn patience() -> Duration {
        Duration::from_secs(60)
    }

    /// Shows what the machine sends as the windows of `app`, one app for
    /// each process that calls this.
    ///
    /// # Errors
    /// If waypipe does not start.
    pub fn show(machine: &Machine, app: &str) -> io::Result<Self> {
        let port = Self::ports() + std::process::id();
        let socket = machine.port(port);
        // One that a crash left would make waypipe refuse to listen.
        let _ = fs::remove_file(&socket);
        // Nothing is compressed, which the machine's waypipe has to be told
        // too: the bytes never leave this PC's memory.
        let waypipe = Command::new("waypipe")
            .args(["--no-gpu", "--compress", "none", "--secctx", app])
            .arg("--socket")
            .arg(&socket)
            .arg("client")
            .stdin(Stdio::null())
            .spawn()?;
        let mut windows = Self {
            waypipe,
            socket,
            port,
        };
        windows.listen()?;
        Ok(windows)
    }

    /// Where the machine sends them.
    #[must_use]
    pub const fn port(&self) -> u32 {
        self.port
    }

    fn listen(&mut self) -> io::Result<()> {
        let began = Instant::now();
        while !self.socket.exists() {
            if self.waypipe.try_wait()?.is_some() || began.elapsed() > Self::patience() {
                return Err(io::Error::other("waypipe did not start"));
            }
            thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        let _ = self.waypipe.kill();
        let _ = self.waypipe.wait();
        let _ = fs::remove_file(&self.socket);
    }
}
