//! Running a program with its output sent to the installer, and waiting for a
//! device node to appear.
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use super::Event;

pub(crate) fn wait_for(path: &Path, timeout: Duration) -> Result<(), String> {
    let start = Instant::now();
    while !path.exists() {
        if start.elapsed() > timeout {
            return Err(format!("{} did not appear", path.display()));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// Runs `program`, sending each line it logs to the installer. With `capture`,
/// standard output is returned rather than shown.
pub(crate) fn command(
    program: &str,
    args: &[&str],
    capture: bool,
    events: &Sender<Event>,
) -> Result<String, String> {
    let _ = events.send(Event::Line(format!("$ {program} {}", args.join(" "))));
    let mut child = Command::new(program)
        .args(args)
        // Plain text: the installer's details are not a terminal and show
        // escapes as-is.
        .env("SYSTEMD_COLORS", "0")
        .env("SYSTEMD_PAGER", "")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;

    let forward = |stream: Box<dyn Read + Send>| {
        let events = events.clone();
        thread::spawn(move || {
            // systemd-pull reports progress with carriage returns.
            for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
                for part in String::from_utf8_lossy(&line).split('\r') {
                    if !part.trim().is_empty() {
                        let _ = events.send(Event::Line(part.trim_end().to_owned()));
                    }
                }
            }
        })
    };
    let stderr = forward(Box::new(child.stderr.take().expect("piped")));
    let mut captured = String::new();
    let stdout = child.stdout.take().expect("piped");
    let stdout_thread = if capture {
        // What is captured is a short answer or a listing, not a download:
        // a program that says more than 16 MiB is stopped.
        let limit = 16 << 20;
        stdout
            .take(limit + 1)
            .read_to_string(&mut captured)
            .map_err(|e| format!("{program}: {e}"))?;
        if captured.len() as u64 > limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{program} said more than {limit} bytes"));
        }
        None
    } else {
        Some(forward(Box::new(stdout)))
    };

    let status = child.wait().map_err(|e| format!("{program}: {e}"))?;
    let _ = stderr.join();
    if let Some(t) = stdout_thread {
        let _ = t.join();
    }
    if status.success() {
        Ok(captured)
    } else {
        Err(format!("{program} failed ({status})"))
    }
}
