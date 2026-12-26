//! The programs the daemon runs: `ip` and the like to their end, and the ones
//! the configuration names for as long as the machine is up.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tracing::{debug, warn};

use super::State;

/// Runs a program to its end, and says whether it succeeded; why not is
/// logged at debug, since a failure here is often an answer (no such route).
pub fn run_quiet(program: &str, args: &[&str]) -> bool {
    match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            debug!(
                program,
                ?args,
                stderr = %String::from_utf8_lossy(&out.stderr).trim(),
                "failed"
            );
            false
        }
        Err(e) => {
            warn!(program, error = %e, "cannot run");
            false
        }
    }
}

pub(super) fn ip(args: &[&str]) -> bool {
    run_quiet("ip", args)
}

/// `ip`, with arguments the library made.
pub fn ip_with(verb: &[&str], args: &[String]) -> bool {
    let mut all = verb.to_vec();
    all.extend(args.iter().map(String::as_str));
    ip(&all)
}

pub(super) fn stop(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

impl State {
    /// Keeps the configuration's programs running.
    pub(super) fn supervise(&mut self) {
        for (command, child, since) in &mut self.running {
            if let Some(c) = child {
                if let Ok(Some(status)) = c.try_wait() {
                    warn!(?command, %status, "exited");
                    *child = None;
                    *since = Instant::now();
                }
            }
            if child.is_none() && since.elapsed() >= Duration::from_secs(1) {
                match Command::new(&command[0])
                    .args(&command[1..])
                    .stdin(Stdio::null())
                    .spawn()
                {
                    Ok(c) => *child = Some(c),
                    Err(e) => {
                        warn!(?command, error = %e, "cannot start");
                        *since = Instant::now();
                    }
                }
            }
        }
    }
}
