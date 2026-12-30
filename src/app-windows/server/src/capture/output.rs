//! What ScreenCaptureKit hands a window's pictures to.

mod pictures;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use app_server_core::{Hub, Tracked};
use macos_calls::screen_capture::{Pictures, Sample};
use macos_calls::Picture;

use super::encoder::Encoder;

/// One window's pictures from ScreenCaptureKit, and what encodes them.
pub(super) struct WindowOutput {
    window: u32,
    hub: Arc<Hub>,
    keyframe: Arc<AtomicBool>,
    encoder: Mutex<Option<Encoder>>,
    epoch: Instant,
    /// The window's latest picture. ScreenCaptureKit sends nothing while a
    /// window stays the same, so a keyframe asked for then is made from it.
    last: Mutex<Option<Last>>,
    /// Set once the stream was told to stop: a screenshot may still come.
    closed: AtomicBool,
    /// Buffers ScreenCaptureKit has sent, for the log to say what the first
    /// few were.
    samples: AtomicU32,
}

#[derive(Clone)]
struct Last {
    image: Picture,
    at: Instant,
    /// Whether it has been pushed out of the encoder since it came.
    flushed: bool,
}

impl Pictures for WindowOutput {
    fn sample(&self, sample: Sample) {
        self.picture(sample);
    }

    fn not_started(&self, error: String) {
        eprintln!("starting capture of window {}: {error}", self.window);
    }

    fn stopped(&self, error: String) {
        eprintln!("capture of window {} stopped: {error}", self.window);
    }
}

impl WindowOutput {
    pub(super) fn new(hub: &Arc<Hub>, tracked: &Tracked) -> Self {
        Self {
            window: tracked.info.window,
            hub: hub.clone(),
            keyframe: tracked.keyframe.clone(),
            encoder: Mutex::new(None),
            epoch: Instant::now(),
            last: Mutex::new(None),
            closed: AtomicBool::new(false),
            samples: AtomicU32::new(0),
        }
    }

    /// Drops the encoder, once the stream has been told to stop.
    pub(super) fn close(&self) {
        self.closed.store(true, Ordering::Relaxed);
        self.encoder.lock().unwrap().take();
    }

    pub(super) fn window(&self) -> u32 {
        self.window
    }

    pub(super) fn has_picture(&self) -> bool {
        self.last.lock().unwrap().is_some()
    }
}
