//! Where the encoder's pictures go: out to the clients that watch.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use app_server_core::Hub;
use app_windows_protocol::Video;
use objc2_core_media::CMSampleBuffer;
use objc2_video_toolbox::VTEncodeInfoFlags;

use super::annex_b::annex_b;

/// What the encoder's output callback needs: where pictures go.
pub(super) struct Sink {
    pub(super) window: u32,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) hub: Arc<Hub>,
    pub(super) keyframe: Arc<AtomicBool>,
    /// Whether a picture has left the encoder yet, for the log.
    pub(super) sent: AtomicBool,
}

/// VideoToolbox's callback with each encoded picture.
pub(super) unsafe extern "C-unwind" fn encoded(
    refcon: *mut c_void,
    _frame: *mut c_void,
    status: i32,
    _flags: VTEncodeInfoFlags,
    sample: *mut CMSampleBuffer,
) {
    if status != 0 || refcon.is_null() {
        return;
    }
    let sink = unsafe { &*(refcon as *const Sink) };
    let Some(sample) = (unsafe { sample.as_ref() }) else {
        // A dropped frame: the next one has to start afresh.
        sink.keyframe.store(true, Ordering::Relaxed);
        return;
    };
    let Some((data, keyframe)) = annex_b(sample) else {
        return;
    };
    let time = unsafe { sample.presentation_time_stamp() };
    if !sink.sent.swap(true, Ordering::Relaxed) {
        eprintln!(
            "window {}: first picture sent, {} bytes{}",
            sink.window,
            data.len(),
            if keyframe { ", a keyframe" } else { "" }
        );
    }
    sink.hub.video(
        Video {
            window: sink.window,
            width: sink.width,
            height: sink.height,
            keyframe,
            micros: u64::try_from(time.value).unwrap_or(0),
            data,
        },
        &sink.keyframe,
    );
}
