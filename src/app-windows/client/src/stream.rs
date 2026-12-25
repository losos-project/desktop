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
use std::io::{self, BufWriter, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use app_windows_protocol::{self as protocol, Message, WindowRef};

use crate::frames::Frames;
use crate::link::Link;
use decoding::{Decoders, Shared};

mod decoding;
mod replay;

#[cfg(target_os = "linux")]
pub use replay::Replay;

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
    frames: &Arc<Frames>,
    stats: Stats,
    sink: &Sink,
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
            let at = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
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
