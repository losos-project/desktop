//! LosOS's server inside the system, started anew for each opening, so that
//! none has what an earlier app left.

use std::{
    fs::{self, File},
    net::SocketAddr,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use app_trial::Failure;
use app_windows_protocol as protocol;

use crate::client::Client;

pub struct Server {
    process: Child,
    log: PathBuf,
}

impl Server {
    /// Starts `program`, and connects to it.
    pub fn start(program: &Path, out: &Path) -> Result<(Self, Client), Failure> {
        fs::create_dir_all(out)?;
        let log = out.join("server.log");
        // It listens here alone, and only while an app is tried.
        let token = "app-trial";
        let token_file = out.join("token");
        fs::write(&token_file, token)?;
        let address = SocketAddr::from(([127, 0, 0, 1], protocol::DEFAULT_PORT));
        let output = File::create(&log)?;
        let process = Command::new(program)
            .args(["--listen", &address.to_string(), "--token-file"])
            .arg(&token_file)
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output)
            .spawn()?;
        let server = Self { process, log };
        let mut last = Failure::from("it was not tried");
        for _ in 0..60 {
            match Client::connect(address, token) {
                Ok(client) => return Ok((server, client)),
                Err(failure) => last = failure,
            }
            thread::sleep(Duration::from_millis(500));
        }
        let said = server.said().join(" / ");
        Err(format!("no connection to LosOS's server: {last}. It said: {said}").into())
    }

    /// The end of what it printed.
    pub fn said(&self) -> Vec<String> {
        let log = fs::read(&self.log).unwrap_or_default();
        let log = String::from_utf8_lossy(&log);
        let mut lines: Vec<_> = log.lines().rev().take(20).map(str::to_owned).collect();
        lines.reverse();
        lines
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
