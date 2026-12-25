//! The aria2c this browser runs: started with the first download, stopped
//! when it is dropped.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tracing::info;

use super::options::{ca_certificate, daemon_args};

/// The aria2c this thread started, and how to talk to it.
pub(super) struct Aria2 {
    child: Child,
    pub(super) port: u16,
    pub(super) secret: String,
}

impl Aria2 {
    /// Starts aria2c with `split` connections a download, `split.1` of
    /// them to any one server, and waits for its RPC port to answer.
    pub(super) fn start(split: (usize, usize)) -> Result<Self, String> {
        let secret = secret().map_err(|e| format!("no randomness for aria2's secret: {e}"))?;
        // A port the kernel has just handed out, given to aria2; another
        // program taking it in between only makes aria2 fail to start.
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|l| l.local_addr())
            .map_err(|e| format!("no loopback port for aria2: {e}"))?
            .port();
        // The secret goes in a configuration file only this user can read,
        // in the sandbox's own /tmp, rather than on aria2's command line,
        // which every process can read in /proc. aria2 reads it at start
        // and it is removed once aria2 answers.
        let conf = std::env::temp_dir().join(format!("danube-aria2-{}.conf", std::process::id()));
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&conf)
            .and_then(|mut f| writeln!(f, "rpc-secret={secret}"))
            .map_err(|e| format!("cannot write aria2's configuration: {e}"))?;
        let child = Command::new("aria2c")
            .arg(format!("--conf-path={}", conf.display()))
            .args(daemon_args(port, split, std::process::id()))
            .args(ca_certificate())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn();
        let child = match child {
            Ok(child) => child,
            Err(error) => {
                let _ = std::fs::remove_file(&conf);
                return Err(format!("cannot run aria2c: {error}"));
            }
        };
        let mut aria2 = Self {
            child,
            port,
            secret,
        };
        let started = Instant::now();
        let answer = loop {
            match aria2.call("aria2.getVersion", vec![]) {
                Ok(version) => break Ok(version),
                Err(error) if started.elapsed() > Duration::from_secs(5) => break Err(error),
                Err(_) => {}
            }
            if let Ok(Some(status)) = aria2.child.try_wait() {
                break Err(format!("aria2c exited ({status})"));
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let _ = std::fs::remove_file(&conf);
        let version = answer.map_err(|e| format!("aria2c did not answer: {e}"))?;
        info!(
            version = version["version"].as_str().unwrap_or("?"),
            port,
            split = split.0,
            per_server = split.1,
            "aria2 is up"
        );
        Ok(aria2)
    }
}

impl Drop for Aria2 {
    fn drop(&mut self) {
        let _ = self.call("aria2.forceShutdown", vec![]);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 128 random bits as hex, for aria2's RPC secret.
fn secret() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
