//! The Bluetooth machine: BlueZ and its bus, and the command port.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::thread;

use serde::{Deserialize, Serialize};
use tracing::warn;

use super::receiver;
use crate::vsock::Listener;

/// The Bluetooth machine's command port: `bluetoothctl`, on the host's
/// behalf.
pub const COMMAND: u32 = 3243;

/// A command on the command port: bluetoothctl's arguments.
#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub args: Vec<String>,
}

/// What it did: its exit status and its output.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Answer {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

/// The Bluetooth machine: BlueZ with its system bus, the receiver for its
/// radio, and the command port the host's bluetoothctl reaches it through.
///
/// # Errors
/// When the command port cannot be listened on.
pub fn bluetooth_machine(bus_config: &Path) -> io::Result<()> {
    // It is PID 1, so it starts the daemons itself, and each again if it stops.
    let commands = Listener::bind(COMMAND)?;
    let config = format!("--config-file={}", bus_config.display());
    thread::scope(|s| {
        s.spawn(|| supervise(&["dbus-daemon", "--nofork", "--nopidfile", &config]));
        s.spawn(|| {
            // bluetoothd wants the bus up; it is the first thing it opens.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !Path::new("/run/dbus/system_bus_socket").exists()
                && std::time::Instant::now() < deadline
            {
                thread::sleep(std::time::Duration::from_millis(100));
            }
            supervise(&["bluetoothd", "--nodetach"]);
        });
        s.spawn(|| {
            if let Err(e) = receiver() {
                warn!(error = %e, "the receiver stopped");
            }
        });
        loop {
            let conn = match commands.accept() {
                Ok(conn) => conn,
                Err(e) => {
                    warn!(error = %e, "cannot take a connection");
                    continue;
                }
            };
            s.spawn(move || {
                if let Err(e) = serve_command(conn) {
                    warn!(error = %e, "cannot answer a command");
                }
            });
        }
    })
}

/// Runs `argv` again whenever it stops, a second later.
fn supervise(argv: &[&str]) {
    loop {
        match std::process::Command::new(argv[0])
            .args(&argv[1..])
            .status()
        {
            Ok(status) => warn!(program = argv[0], %status, "stopped; starting it again"),
            Err(e) => warn!(program = argv[0], error = %e, "cannot start; trying again"),
        }
        thread::sleep(std::time::Duration::from_secs(1));
    }
}

fn serve_command(conn: File) -> io::Result<()> {
    let mut reader = io::BufReader::new(conn.try_clone()?);
    let mut line = String::new();
    io::BufRead::read_line(&mut reader, &mut line)?;
    let request: Request = serde_json::from_str(&line).map_err(io::Error::other)?;
    let answer = match std::process::Command::new("bluetoothctl")
        .args(&request.args)
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(out) => Answer {
            status: out.status.code().unwrap_or(1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        },
        Err(e) => Answer {
            status: 127,
            stderr: format!("bluetoothctl: {e}\n"),
            ..Default::default()
        },
    };
    let mut conn = conn;
    let mut out = serde_json::to_vec(&answer).map_err(io::Error::other)?;
    out.push(b'\n');
    conn.write_all(&out)
}
