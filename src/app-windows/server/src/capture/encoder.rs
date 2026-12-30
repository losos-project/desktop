//! A window's H.264 encoder, a VideoToolbox session of its own.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use app_server_core::Hub;
use macos_calls::video_toolbox::{self, Settings};
use macos_calls::Picture;

use super::sink::Sink;
use super::FPS;

/// Whether this Mac encodes in hardware: answered once, by an encoder made
/// for the purpose, for the welcome a client gets.
pub fn encoder_kind() -> &'static str {
    static KIND: OnceLock<&'static str> = OnceLock::new();
    KIND.get_or_init(|| match video_toolbox::Encoder::hardware() {
        Some(true) => "hardware",
        Some(false) => "software",
        None => "none",
    })
}

pub(super) struct Encoder {
    session: video_toolbox::Encoder,
    window: u32,
    pub(super) width: usize,
    pub(super) height: usize,
}

impl Encoder {
    pub(super) fn new(
        width: usize,
        height: usize,
        window: u32,
        hub: Arc<Hub>,
        keyframe: Arc<AtomicBool>,
    ) -> Option<Self> {
        let sink = Sink::new(window, (width, height), hub, keyframe);
        let settings = Settings::new(width, height, FPS, Self::bit_rate(width, height));
        let session = video_toolbox::Encoder::new(&settings, move |picture| sink.encoded(picture));
        if session.is_none() {
            eprintln!("no H.264 encoder for {width}x{height}");
        }
        Some(Self {
            session: session?,
            window,
            width,
            height,
        })
    }

    /// A tenth of a bit per pixel at the frame rate, the rate text stays
    /// sharp at, within what a gigabit link carries easily.
    fn bit_rate(width: usize, height: usize) -> i32 {
        let pixels = i64::try_from(width * height).unwrap_or(i64::MAX);
        let rate = pixels.saturating_mul(i64::from(FPS)) / 10;
        i32::try_from(rate)
            .unwrap_or(i32::MAX)
            .clamp(2_000_000, 80_000_000)
    }

    pub(super) fn encode(&self, image: &Picture, micros: i64, keyframe: bool) {
        if let Err(status) = self.session.encode(image, micros, keyframe) {
            eprintln!("encoding a picture of window {}: {status}", self.window);
        }
    }

    /// Has every picture given so far come out.
    pub(super) fn flush(&self) {
        if let Err(status) = self.session.flush() {
            eprintln!("finishing pictures of window {}: {status}", self.window);
        }
    }
}
