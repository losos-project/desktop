//! One window's pictures.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_server_core::{Hub, Tracked};
use app_windows_protocol::Video;

use crate::capture::{Grab, Latest, Waited};
use crate::encode::Encoder;

/// What one window's thread works with.
pub struct Stream<'a> {
    hub: &'a Arc<Hub>,
    id: u32,
    tracked: &'a Tracked,
    latest: Arc<Latest>,
    encoder: Option<Encoder>,
    epoch: Instant,
    sent: bool,
}

impl<'a> Stream<'a> {
    pub fn new(hub: &'a Arc<Hub>, id: u32, tracked: &'a Tracked) -> Self {
        Stream {
            hub,
            id,
            tracked,
            latest: Arc::new(Latest::default()),
            encoder: None,
            epoch: Instant::now(),
            sent: false,
        }
    }

    /// The window's pictures until told to stop or it cannot be captured.
    ///
    /// # Errors
    ///
    /// When capturing or encoding fails.
    pub fn run(mut self, stop: &AtomicBool) -> Result<(), String> {
        let control = Grab::start(self.id, &self.latest)?;
        let mut seen = 0;
        let mut outcome = Ok(());
        while !stop.load(Ordering::Relaxed) && outcome.is_ok() {
            let (waited, count) = self.latest.wait(seen, Duration::from_millis(50));
            outcome = match waited {
                Waited::Closed => break,
                Waited::Fresh => {
                    seen = count;
                    self.send()
                }
                // Nothing new on the window, but a viewer that just joined
                // or lost its place needs a picture to start from.
                Waited::Idle if self.tracked.keyframe.load(Ordering::Relaxed) => self.send(),
                Waited::Idle => Ok(()),
            };
        }
        let _ = control.stop();
        outcome
    }

    /// Encodes the newest picture and hands it to the hub.
    fn send(&mut self) -> Result<(), String> {
        let latest = self.latest.clone();
        latest
            .read(|bgra, width, height| self.encode(bgra, width, height))
            .unwrap_or(Ok(()))
    }

    fn encode(&mut self, bgra: &[u8], width: u32, height: u32) -> Result<(), String> {
        let keyframe = &self.tracked.keyframe;
        let size = (width & !1, height & !1);
        if self
            .encoder
            .as_ref()
            .is_none_or(|e| (e.width, e.height) != size)
        {
            self.encoder = Some(Encoder::new(width, height)?);
            keyframe.store(true, Ordering::Relaxed);
        }
        let Some(encoder) = self.encoder.as_mut() else {
            return Ok(());
        };
        if keyframe.swap(false, Ordering::Relaxed) {
            encoder.force_keyframe();
        }
        let Some(out) = encoder.encode(bgra, width)? else {
            return Ok(());
        };
        if !self.sent {
            self.sent = true;
            eprintln!(
                "window {}: first picture sent, {} bytes{}",
                self.id,
                out.data.len(),
                if out.keyframe { ", a keyframe" } else { "" }
            );
        }
        let video = Video {
            window: self.id,
            width: size.0,
            height: size.1,
            keyframe: out.keyframe,
            micros: u64::try_from(self.epoch.elapsed().as_micros()).unwrap_or(u64::MAX),
            data: out.data,
        };
        self.hub.video(video, keyframe);
        Ok(())
    }
}
