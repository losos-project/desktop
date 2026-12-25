//! A window's H.264 encoder, a VideoToolbox session of its own.

mod annex_b;
mod session;
mod sink;

use std::ptr;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};

use app_server_core::Hub;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString};
use objc2_core_media::{CMTime, CMTimeFlags};
use objc2_video_toolbox::{kVTEncodeFrameOptionKey_ForceKeyFrame, VTCompressionSession};

use session::configure;
use sink::{encoded, Sink};

/// Whether this Mac encodes in hardware: answered once, by an encoder made
/// for the purpose, for the welcome a client gets.
pub fn encoder_kind() -> &'static str {
    static KIND: OnceLock<&'static str> = OnceLock::new();
    KIND.get_or_init(|| {
        let flag = Arc::new(AtomicBool::new(false));
        match Encoder::open(1280, 720) {
            Some((session, true)) => {
                drop((session, flag));
                "hardware"
            }
            Some(_) => "software",
            None => "none",
        }
    })
}

pub(super) struct Encoder {
    session: CFRetained<VTCompressionSession>,
    // Boxed so its address, which the session holds, stays put; dropped
    // only after the session is invalidated (Drop below).
    sink: *mut Sink,
    pub(super) width: usize,
    pub(super) height: usize,
}

// SAFETY: a compression session may be used from any thread, one at a time,
// which the Mutex around each Encoder makes sure of.
unsafe impl Send for Encoder {}

impl Encoder {
    pub(super) fn new(
        width: usize,
        height: usize,
        window: u32,
        hub: Arc<Hub>,
        keyframe: Arc<AtomicBool>,
    ) -> Option<Self> {
        let sink = Box::into_raw(Box::new(Sink {
            window,
            width: u32::try_from(width).unwrap_or(u32::MAX),
            height: u32::try_from(height).unwrap_or(u32::MAX),
            hub,
            keyframe,
            sent: AtomicBool::new(false),
        }));
        let Some((session, _)) = Self::open_with(width, height, Some(encoded), sink.cast()) else {
            drop(unsafe { Box::from_raw(sink) });
            eprintln!("no H.264 encoder for {width}x{height}");
            return None;
        };
        configure(&session, width, height);
        Some(Encoder {
            session,
            sink,
            width,
            height,
        })
    }

    pub(super) fn encode(
        &self,
        image: &objc2_core_video::CVImageBuffer,
        micros: i64,
        keyframe: bool,
    ) {
        let force;
        let properties = if keyframe {
            force = CFDictionary::<CFString, CFBoolean>::from_slices(
                &[unsafe { kVTEncodeFrameOptionKey_ForceKeyFrame }],
                &[CFBoolean::new(true)],
            );
            Some(force.as_opaque())
        } else {
            None
        };
        let time = CMTime {
            value: micros,
            timescale: 1_000_000,
            flags: CMTimeFlags::Valid,
            epoch: 0,
        };
        let status = unsafe {
            self.session.encode_frame(
                image,
                time,
                CMTime {
                    value: 0,
                    timescale: 0,
                    flags: CMTimeFlags::empty(),
                    epoch: 0,
                },
                properties,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if status != 0 {
            eprintln!("encoding a picture of window {}: {status}", unsafe {
                (*self.sink).window
            });
        }
    }

    /// Has every picture given so far come out.
    pub(super) fn flush(&self) {
        let all = CMTime {
            value: 0,
            timescale: 0,
            flags: CMTimeFlags::empty(),
            epoch: 0,
        };
        let status = unsafe { self.session.complete_frames(all) };
        if status != 0 {
            eprintln!("finishing pictures of window {}: {status}", unsafe {
                (*self.sink).window
            });
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            // Flushes and stops the callback before its sink goes.
            self.session.invalidate();
            drop(Box::from_raw(self.sink));
        }
    }
}
