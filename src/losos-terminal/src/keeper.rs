//! What the container's first program does for the rest of its life.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use rustix::process::{WaitOptions, wait};

/// Takes in what other programs leave, and says when nothing runs any more.
/// The computer decides then: a window may be on its way in.
#[derive(Debug)]
pub struct Keeper {
    holder: u32,
    /// Ends when the container is to end.
    computer: UnixStream,
}

impl Keeper {
    pub const fn new(holder: u32, computer: UnixStream) -> Self {
        Self { holder, computer }
    }

    pub fn keep(self) -> ExitCode {
        thread::spawn(|| {
            loop {
                if wait(WaitOptions::empty()).is_err() {
                    thread::sleep(Duration::from_secs(1));
                }
            }
        });
        let holder = self.holder;
        if let Ok(mut computer) = self.computer.try_clone() {
            thread::spawn(move || {
                loop {
                    thread::sleep(Duration::from_secs(10));
                    if !Self::busy(holder) && computer.write_all(&[0]).is_err() {
                        return;
                    }
                }
            });
        }
        // The kernel ends every other program with this one.
        let _ = (&self.computer).read(&mut [0]);
        ExitCode::SUCCESS
    }

    /// Whether anything runs but this program and what it started itself.
    fn busy(holder: u32) -> bool {
        let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
        entries
            .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
            .filter(|&process| process != 1 && process != holder)
            .any(|process| {
                let name = std::fs::read_to_string(format!("/proc/{process}/comm"));
                name.is_ok_and(|name| !matches!(name.trim(), "waypipe" | "losos-terminal"))
            })
    }
}
