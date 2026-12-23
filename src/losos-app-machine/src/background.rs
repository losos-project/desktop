//! The programs that run beside a machine for as long as it does.

use std::path::PathBuf;
use std::process::Child;
use std::thread::sleep;
use std::time::{Duration, Instant};

use miette::{IntoDiagnostic, Result, bail};

/// Each program with the socket it listens on. They are stopped when this
/// is dropped.
#[derive(Debug, Default)]
pub struct Background(Vec<(Child, PathBuf)>);

impl Background {
    pub fn add(&mut self, program: Child, socket: PathBuf) {
        self.0.push((program, socket));
    }

    /// Waits until every one listens.
    pub fn ready(&mut self) -> Result<()> {
        let started = Instant::now();
        for (program, socket) in &mut self.0 {
            while !socket.exists() {
                if let Some(status) = program.try_wait().into_diagnostic()? {
                    bail!("what serves {} ended: {status}", socket.display());
                }
                if started.elapsed() > Duration::from_secs(20) {
                    bail!("nothing listens at {}", socket.display());
                }
                sleep(Duration::from_millis(5));
            }
        }
        Ok(())
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        for (program, _) in &mut self.0 {
            // An error here means it ended by itself.
            let _ = program.kill();
            let _ = program.wait();
        }
    }
}
