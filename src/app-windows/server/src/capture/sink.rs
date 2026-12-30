//! Where the encoder's pictures go: out to the clients that watch.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use app_server_core::Hub;
use app_windows_protocol::Video;
use macos_calls::video_toolbox::Encoded;

use crate::annex_b::AnnexB;

/// What an encoder's output needs: where pictures go.
pub(super) struct Sink {
    window: u32,
    width: u32,
    height: u32,
    hub: Arc<Hub>,
    keyframe: Arc<AtomicBool>,
    /// Whether a picture has left the encoder yet, for the log.
    sent: AtomicBool,
}

impl Sink {
    /// For pictures of `width` times `height` pixels of `window`.
    pub(super) fn new(
        window: u32,
        (width, height): (usize, usize),
        hub: Arc<Hub>,
        keyframe: Arc<AtomicBool>,
    ) -> Self {
        Self {
            window,
            width: u32::try_from(width).unwrap_or(u32::MAX),
            height: u32::try_from(height).unwrap_or(u32::MAX),
            hub,
            keyframe,
            sent: AtomicBool::new(false),
        }
    }

    /// Each encoded picture, or `None` for one the encoder dropped.
    pub(super) fn encoded(&self, picture: Option<Encoded>) {
        let Some(picture) = picture else {
            // The next one has to start afresh.
            self.keyframe.store(true, Ordering::Relaxed);
            return;
        };
        let data = AnnexB::picture(picture.parameter_sets(), picture.units());
        if !self.sent.swap(true, Ordering::Relaxed) {
            eprintln!(
                "window {}: first picture sent, {} bytes{}",
                self.window,
                data.len(),
                if picture.is_keyframe() {
                    ", a keyframe"
                } else {
                    ""
                }
            );
        }
        self.hub.video(
            Video {
                window: self.window,
                width: self.width,
                height: self.height,
                keyframe: picture.is_keyframe(),
                micros: u64::try_from(picture.micros()).unwrap_or(0),
                data,
            },
            &self.keyframe,
        );
    }
}
