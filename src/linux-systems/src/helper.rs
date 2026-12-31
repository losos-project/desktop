//! The programs beside a machine: QEMU has neither part itself.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// A program that serves one of a machine's devices at a socket, until the
/// machine has gone.
pub struct Helper {
    child: Child,
    socket: PathBuf,
}

impl Helper {
    /// The machine's vsock, over which its apps' windows come: a process of
    /// the person's own, so that no one else's machine or program is on the
    /// other end.
    pub fn vsock(socket: PathBuf, door: &Path) -> io::Result<Self> {
        // Linux splits what is over 32 KiB over several buffers, and this
        // program drops what is not in one. A window's picture is far over it.
        let packet = ["--tx-buffer-size", "32000"];
        let _ = fs::remove_file(door);
        let mut command = Command::new("vhost-device-vsock");
        command
            .args(["--guest-cid", "3"])
            .args(packet)
            .arg("--socket")
            .arg(&socket)
            .arg("--uds-path")
            .arg(door);
        Self::start(command, socket)
    }

    /// LosOS's programs, which the machine can read and not change: its half
    /// of the app windows is among them, always the one that fits this half.
    pub fn store(socket: PathBuf) -> io::Result<Self> {
        let mut command = Command::new("virtiofsd");
        command
            .args(["--shared-dir", "/nix/store", "--readonly"])
            .args(["--cache", "always", "--inode-file-handles=never"])
            .args(["--log-level", "warn"])
            .arg("--socket-path")
            .arg(&socket);
        Self::start(command, socket)
    }

    fn start(mut command: Command, socket: PathBuf) -> io::Result<Self> {
        // One that a crash left would look like a new one.
        let _ = fs::remove_file(&socket);
        let child = command.stdin(Stdio::null()).spawn()?;
        let mut helper = Self { child, socket };
        let began = Instant::now();
        while !helper.socket.exists() {
            if helper.child.try_wait()?.is_some() || began.elapsed() > Duration::from_mins(1) {
                let name = command.get_program().to_string_lossy().into_owned();
                return Err(io::Error::other(format!("{name} did not start")));
            }
            thread::sleep(Duration::from_millis(20));
        }
        Ok(helper)
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.socket);
    }
}
