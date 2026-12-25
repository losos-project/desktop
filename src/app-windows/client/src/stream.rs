//! What comes from the guest, turned into events: control messages in the
//! order they came, and each window's latest picture.
//!
//! One thread reads the connection. Each window's video goes to a decoding
//! thread of its own (stream/decoding.rs), and its pictures land in a mailbox that
//! keeps only the newest (frames.rs): whoever shows them takes one when it
//! can draw, and pictures it had no time for are skipped rather than queued
//! behind.
//!
//! Everything read can also be written to a recording, which `replay` plays
//! back without a guest, timed as it came.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use app_windows_protocol::{self as protocol, Message, WindowRef};

use crate::frames::Frames;
use crate::link::Link;
use decoding::{Decoders, Shared};

mod decoding;

pub enum Event {
    /// Anything but video, as it came.
    Message(Message),
    /// The window has a new picture in [`Frames`].
    Picture(u32),
    /// The guest hung up, or the recording ended.
    Lost(String),
}

pub type Sink = Arc<dyn Fn(Event) + Send + Sync>;

/// What a window's video has cost, for `record`'s report.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct WindowStats {
    pub pictures: u64,
    pub keyframes: u64,
    pub bytes: u64,
    /// Pictures skipped because decoding fell behind or failed.
    pub skipped: u64,
    pub decode_micros: u64,
    pub on_gpu: bool,
    /// Guest time of the first and last picture, for the frame rate.
    pub first_micros: u64,
    pub last_micros: u64,
}

pub type Stats = Arc<Mutex<HashMap<u32, WindowStats>>>;

pub struct Options {
    pub hardware: bool,
    pub recording: Option<File>,
    /// Decode every picture, waiting for the decoder rather than skipping
    /// ahead. A recording played back has no guest to send a keyframe
    /// after a skip, so it waits instead; it can, being a file.
    pub every_picture: bool,
}

/// Reads the guest until it hangs up. `link` asks for keyframes when a
/// decoder loses its place.
pub fn run(
    mut reader: impl Read,
    link: Link,
    options: Options,
    frames: Arc<Frames>,
    stats: Stats,
    sink: Sink,
) {
    let mut recording = options.recording.map(BufWriter::new);
    let started = Instant::now();
    let mut decoders = Decoders::new(
        options.hardware,
        options.every_picture,
        Shared {
            link,
            frames: frames.clone(),
            stats,
            sink: sink.clone(),
        },
    );
    loop {
        let message = match protocol::read(&mut reader) {
            Ok(m) => m,
            Err(e) => {
                sink(Event::Lost(if e.kind() == io::ErrorKind::UnexpectedEof {
                    "the guest hung up".into()
                } else {
                    e.to_string()
                }));
                return;
            }
        };
        // What the guest's clipboard held is the person's, not a test's to
        // keep: a recording gets everything but that.
        if let (Some(out), false) = (recording.as_mut(), matches!(message, Message::Clipboard(_))) {
            let at = started.elapsed().as_micros() as u64;
            // A full disk ends the recording, not the session.
            if out
                .write_all(&at.to_le_bytes())
                .and_then(|()| out.write_all(&message.encode()))
                .and_then(|()| out.flush())
                .is_err()
            {
                eprintln!("app-windows: the recording stopped: could not write it");
                recording = None;
            }
        }
        match message {
            Message::Video(video) => decoders.video(video),
            Message::WindowOpened(ref info) => {
                frames.open(info.window);
                sink(Event::Message(message));
            }
            Message::WindowClosed(WindowRef { window }) => {
                decoders.close(window);
                frames.close(window);
                sink(Event::Message(message));
            }
            other => sink(Event::Message(other)),
        }
    }
}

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
            let due = Duration::from_micros((micros as f64 / self.speed) as u64);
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
    use app_windows_protocol::{WindowInfo, WindowKind};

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
