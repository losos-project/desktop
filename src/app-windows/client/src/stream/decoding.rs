//! Each window's video through a decoding thread of its own, so a big
//! window does not hold up a small one.
//!
//! The guest chooses the windows and what their video says, so what that may
//! cost here has limits: so many threads, counted until they have ended, and
//! all they keep out of one [`Memory`](crate::frames::memory::Memory).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use app_windows_protocol::{Message, Video, WindowRef};
use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};

use crate::frames::memory::Share;
use crate::frames::{Frames, Mailbox};
use crate::link::Link;
use crate::stream::{Sink, Stats, WindowStats};
use worker::Worker;

#[cfg(test)]
mod tests;
mod worker;

/// What every decoding thread works with.
#[derive(Clone)]
pub struct Shared {
    /// Asks for a keyframe when a decoder loses its place.
    pub link: Link,
    pub frames: Arc<Frames>,
    pub stats: Stats,
    pub sink: Sink,
}

/// The decoding threads of the windows that are open.
pub struct Decoders {
    hardware: bool,
    every_picture: bool,
    shared: Shared,
    windows: HashMap<u32, Queue>,
    /// Every thread has a clone until it ends, which is after its window
    /// closed: it finishes what it was given.
    running: Arc<()>,
    /// Holds one item for each picture being decoded. How much memory one
    /// takes is known only once it is decoded, so only so many are at once.
    turns: (Sender<()>, Receiver<()>),
}

/// One window's video, waiting for its thread.
struct Queue {
    videos: Sender<(Video, Share)>,
    /// Pictures are skipped until a keyframe comes.
    lost: Arc<AtomicBool>,
}

impl Decoders {
    pub fn new(hardware: bool, every_picture: bool, shared: Shared) -> Self {
        Decoders {
            hardware,
            every_picture,
            shared,
            windows: HashMap::new(),
            running: Arc::new(()),
            turns: bounded(8),
        }
    }

    /// Hands a window's next picture to its thread. A window that is not
    /// open has no pictures.
    pub fn video(&mut self, video: Video) {
        let window = video.window;
        if !self.windows.contains_key(&window) {
            let Some(mailbox) = self.shared.frames.mailbox(window) else {
                return;
            };
            let Some(queue) = self.start(window, mailbox) else {
                eprintln!("app-windows: no decoder for window {window}; its pictures are dropped");
                return;
            };
            self.windows.insert(window, queue);
        }
        let queue = &self.windows[&window];
        let keyframe = video.keyframe;
        let share = self.shared.frames.memory.reserve(video.data.len());
        let kept = share.is_some_and(|share| {
            if self.every_picture {
                // Only fails once the decoder has given up.
                let _ = queue.videos.send((video, share));
                return true;
            }
            let sent = queue.videos.try_send((video, share));
            !matches!(sent, Err(TrySendError::Full(_)))
        });
        if !kept {
            // Every picture after this one depends on it, so the decoder
            // waits for the keyframe asked for here.
            if !keyframe {
                queue.lost.store(true, Ordering::Relaxed);
                self.shared.ask_keyframe(window);
            }
            self.shared.count(window, |s| s.skipped += 1);
        }
    }

    /// Ends the window's thread, by dropping its sender.
    pub fn close(&mut self, window: u32) {
        self.windows.remove(&window);
    }

    /// How many decoding threads there are, those of closed windows too.
    fn running(&self) -> usize {
        Arc::strong_count(&self.running) - 1
    }

    /// A decoding thread, a decoder each: there is a limit to how many.
    fn start(&self, window: u32, mailbox: Arc<Mailbox>) -> Option<Queue> {
        if self.running() >= 64 {
            return None;
        }
        // Two waiting are enough to keep a decoder busy; more is only
        // latency.
        let (videos, waiting) = bounded(2);
        // Until a keyframe comes there is nothing to decode against.
        let lost = Arc::new(AtomicBool::new(true));
        let worker = Worker {
            window,
            mailbox,
            lost: lost.clone(),
            shared: self.shared.clone(),
            turns: self.turns.clone(),
        };
        let hardware = self.hardware;
        let running = self.running.clone();
        thread::Builder::new()
            .name(format!("decode {window}"))
            .spawn(move || {
                worker.run(hardware, &waiting);
                drop(running);
            })
            .ok()?;
        Some(Queue { videos, lost })
    }
}

impl Shared {
    fn ask_keyframe(&self, window: u32) {
        self.link.send(Message::Keyframe(WindowRef { window }));
    }

    fn count(&self, window: u32, change: impl FnOnce(&mut WindowStats)) {
        change(self.stats.lock().unwrap().entry(window).or_default());
    }
}
