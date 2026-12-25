//! A recording read back in the guest's place.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use app_windows_protocol as protocol;

/// A recording read back at the pace it was made, as if from the guest.
pub struct Replay {
    file: BufReader<File>,
    started: Instant,
    /// The rest of the current message, once its time has come.
    pending: Vec<u8>,
    at: usize,
    speed: f64,
}

impl Replay {
    pub fn open(path: &Path, speed: f64) -> io::Result<Self> {
        Ok(Replay {
            file: BufReader::new(File::open(path)?),
            started: Instant::now(),
            pending: Vec::new(),
            at: 0,
            speed,
        })
    }
}

impl Read for Replay {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at == self.pending.len() {
            let mut header = [0u8; 12];
            self.file.read_exact(&mut header)?;
            let micros = u64::from_le_bytes(header[..8].try_into().unwrap());
            let length = u32::from_le_bytes(header[8..].try_into().unwrap()) as usize;
            if length == 0 || length > protocol::MAX_MESSAGE {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "not a recording",
                ));
            }
            // A time past what a duration holds never comes.
            let seconds = Duration::from_micros(micros).as_secs_f64() / self.speed;
            let due = Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX);
            if let Some(wait) = due.checked_sub(self.started.elapsed()) {
                thread::sleep(wait);
            }
            self.pending.clear();
            self.pending.extend_from_slice(&header[8..]);
            self.pending.resize(4 + length, 0);
            self.file.read_exact(&mut self.pending[4..])?;
            self.at = 0;
        }
        let n = buf.len().min(self.pending.len() - self.at);
        buf[..n].copy_from_slice(&self.pending[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_windows_protocol::{Message, WindowInfo, WindowKind, WindowRef};

    #[test]
    fn replays_what_was_recorded() {
        let path = std::env::temp_dir().join(format!("app-windows-replay-{}", std::process::id()));
        let opened = Message::WindowOpened(WindowInfo {
            window: 3,
            app: "com.apple.TextEdit".into(),
            title: "Untitled".into(),
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
            scale: 2.0,
            kind: WindowKind::Normal,
            parent: None,
        });
        let closed = Message::WindowClosed(WindowRef { window: 3 });
        let mut file = Vec::new();
        for (at, m) in [(0u64, &opened), (20_000, &closed)] {
            file.extend_from_slice(&at.to_le_bytes());
            file.extend_from_slice(&m.encode());
        }
        std::fs::write(&path, file).unwrap();
        let mut replay = Replay::open(&path, 1.0).unwrap();
        let started = Instant::now();
        assert_eq!(protocol::read(&mut replay).unwrap(), opened);
        assert_eq!(protocol::read(&mut replay).unwrap(), closed);
        assert!(started.elapsed() >= Duration::from_millis(20));
        assert!(protocol::read(&mut replay).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
