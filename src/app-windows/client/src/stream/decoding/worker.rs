//! One window's decoding thread: video in, pictures to its mailbox.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use app_windows_protocol::Video;
use crossbeam_channel::{Receiver, Sender};

use super::Shared;
use crate::decode::Decoder;
use crate::frames::memory::Share;
use crate::frames::Mailbox;
use crate::stream::Event;

/// One window's decoding thread.
pub struct Worker {
    pub window: u32,
    pub mailbox: Arc<Mailbox>,
    pub lost: Arc<AtomicBool>,
    pub shared: Shared,
    pub turns: (Sender<()>, Receiver<()>),
}

impl Worker {
    pub fn run(self, hardware: bool, waiting: &Receiver<(Video, Share)>) {
        let window = self.window;
        let mut decoder = match Decoder::new(hardware, self.shared.frames.memory.clone()) {
            Ok(decoder) => decoder,
            Err(e) => return eprintln!("app-windows: window {window}: {e}"),
        };
        self.shared.count(window, |s| s.on_gpu = decoder.on_gpu());
        for (video, _share) in waiting {
            if video.keyframe {
                self.lost.store(false, Ordering::Relaxed);
            } else if self.lost.load(Ordering::Relaxed) {
                self.shared.count(window, |s| s.skipped += 1);
                continue;
            }
            self.decode(&mut decoder, &video);
        }
    }

    fn decode(&self, decoder: &mut Decoder, video: &Video) {
        let window = self.window;
        // Neither fails: this thread holds both ends.
        let _ = self.turns.0.send(());
        let started = Instant::now();
        let result = decoder.decode(&video.data);
        let took = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        let _ = self.turns.1.recv();
        self.shared.count(window, |s| {
            s.bytes += video.data.len() as u64;
            s.decode_micros += took;
            match result {
                Ok(Some(_)) => {
                    if s.pictures == 0 {
                        s.first_micros = video.micros;
                    }
                    s.pictures += 1;
                    s.keyframes += u64::from(video.keyframe);
                    s.last_micros = video.micros;
                }
                Ok(None) => {}
                Err(_) => s.skipped += 1,
            }
        });
        match result {
            Ok(Some(picture)) => {
                if self.mailbox.put(picture) {
                    (self.shared.sink)(Event::Picture(window));
                }
            }
            Ok(None) => {}
            Err(e) => {
                eprintln!("app-windows: window {window}: {e}; asking for a keyframe");
                self.lost.store(true, Ordering::Relaxed);
                self.shared.ask_keyframe(window);
            }
        }
    }
}
