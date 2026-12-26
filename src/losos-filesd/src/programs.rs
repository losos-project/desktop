//! The programs the configuration keeps running beside the daemon.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use tracing::warn;

/// Each command line, its process while there is one, and when it last
/// stopped or would not start.
pub struct Programs(Vec<(Vec<String>, Option<Child>, Instant)>);

impl Programs {
    pub fn new(commands: &[Vec<String>]) -> Self {
        Programs(
            commands
                .iter()
                .map(|c| {
                    (
                        c.clone(),
                        None,
                        Instant::now().checked_sub(Duration::from_secs(1)).unwrap(),
                    )
                })
                .collect(),
        )
    }

    /// Starts each one that is not running, a second after it stopped.
    pub fn keep_running(&mut self) {
        for (command, child, since) in &mut self.0 {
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

    pub fn kill(&mut self) {
        for (_, child, _) in &mut self.0 {
            if let Some(c) = child {
                let _ = c.kill();
            }
        }
    }
}
