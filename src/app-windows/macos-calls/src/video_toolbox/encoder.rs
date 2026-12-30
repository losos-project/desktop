//! An H.264 encoder, a compression session of its own.

use std::ffi::c_void;
use std::ptr;
use std::sync::Arc;

use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString};
use objc2_core_media::{CMSampleBuffer, CMTime, CMTimeFlags};
use objc2_video_toolbox::{
    kVTEncodeFrameOptionKey_ForceKeyFrame, VTCompressionSession, VTEncodeInfoFlags,
};

use super::session::Session;
use super::Encoded;
use crate::callback::Callback;
use crate::Picture;

/// Who an encoder's pictures are for.
type Receive = dyn Fn(Option<Encoded>) + Send + Sync;

/// How an encoder is set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    width: usize,
    height: usize,
    pictures_per_second: i32,
    bit_rate: i32,
}

impl Settings {
    /// For pictures of `width` times `height` pixels, of which to expect
    /// `pictures_per_second`, in `bit_rate` bits a second on average.
    #[must_use]
    pub fn new(width: usize, height: usize, pictures_per_second: i32, bit_rate: i32) -> Self {
        Self {
            width,
            height,
            pictures_per_second,
            bit_rate,
        }
    }

    pub(super) fn pictures_per_second(&self) -> i32 {
        self.pictures_per_second
    }

    pub(super) fn bit_rate(&self) -> i32 {
        self.bit_rate
    }
}

/// An encoder: real time, no reordered pictures, and keyframes only when
/// they are asked for.
pub struct Encoder {
    session: CFRetained<VTCompressionSession>,
    /// The session's own share of who gets the pictures, from
    /// `Arc::into_raw`, given back when the session is over.
    receive: *const Arc<Receive>,
}

// SAFETY: a compression session may be used from any thread, one at a time,
// which not being Sync makes sure of; `Receive` may be too.
unsafe impl Send for Encoder {}

impl Encoder {
    /// Whether this Mac encodes in hardware, or `None` if not at all.
    #[must_use]
    pub fn hardware() -> Option<bool> {
        // SAFETY: there is no callback.
        let opened = unsafe { Session::open(1280, 720, None, ptr::null_mut()) };
        opened.map(|(_, hardware)| hardware)
    }

    /// An encoder, if this Mac has one for such pictures. `receive` gets
    /// each encoded picture on a thread of VideoToolbox's, and `None` for
    /// one that was dropped. A panic there ends the program.
    #[must_use]
    pub fn new(
        settings: &Settings,
        receive: impl Fn(Option<Encoded>) + Send + Sync + 'static,
    ) -> Option<Self> {
        let (width, height) = (settings.width, settings.height);
        let receive: Arc<Receive> = Arc::new(receive);
        let receive = Arc::into_raw(Arc::new(receive));
        // SAFETY: `Self::encoded` takes this share of `receive`, which only `drop`
        // gives back, once the session is over.
        let opened = unsafe {
            Session::open(
                width,
                height,
                Some(Self::encoded),
                receive.cast_mut().cast(),
            )
        };
        let Some((session, _)) = opened else {
            // SAFETY: from `into_raw`, and no session has it.
            drop(unsafe { Arc::from_raw(receive) });
            return None;
        };
        Session::configure(&session, settings);
        Some(Self { session, receive })
    }

    /// Has a picture encoded, whose time is `micros`.
    ///
    /// # Errors
    /// VideoToolbox's number for what went wrong.
    pub fn encode(&self, picture: &Picture, micros: i64, keyframe: bool) -> Result<(), i32> {
        let force = keyframe.then(|| {
            CFDictionary::<CFString, CFBoolean>::from_slices(
                // SAFETY: a name the framework sets before anything can run.
                &[unsafe { kVTEncodeFrameOptionKey_ForceKeyFrame }],
                &[CFBoolean::new(true)],
            )
        });
        let time = CMTime {
            value: micros,
            timescale: 1_000_000,
            flags: CMTimeFlags::Valid,
            epoch: 0,
        };
        // SAFETY: whole objects, the option's value is a boolean, and null
        // means that the callback needs nothing more and nobody asks how it
        // went.
        let status = unsafe {
            self.session.encode_frame(
                picture.buffer(),
                time,
                Self::no_time(),
                force.as_deref().map(CFDictionary::as_opaque),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        Self::done(status)
    }

    /// Has every picture given so far come out, and waits for them.
    ///
    /// # Errors
    /// VideoToolbox's number for what went wrong.
    pub fn flush(&self) -> Result<(), i32> {
        // SAFETY: no time means all of them.
        Self::done(unsafe { self.session.complete_frames(Self::no_time()) })
    }

    /// VideoToolbox's callback with each encoded picture.
    ///
    /// # Safety
    /// `receive` is an [`Encoder`]'s, whose session is not over; `sample` is null
    /// or valid.
    unsafe extern "C-unwind" fn encoded(
        receive: *mut c_void,
        _frame: *mut c_void,
        status: i32,
        _flags: VTEncodeInfoFlags,
        sample: *mut CMSampleBuffer,
    ) {
        if status != 0 {
            return;
        }
        let receive = receive.cast_const().cast::<Arc<Receive>>();
        // SAFETY: the session's share is not given back yet, so there is one to
        // add this call's to.
        let receive = unsafe {
            Arc::increment_strong_count(receive);
            Arc::from_raw(receive)
        };
        // SAFETY: the caller's promise.
        let sample = unsafe { sample.as_ref() };
        Callback::run(|| match sample {
            None => receive(None),
            Some(sample) => {
                if let Some(picture) = Encoded::new(sample) {
                    receive(Some(picture));
                }
            }
        });
    }

    fn done(status: i32) -> Result<(), i32> {
        if status == 0 {
            Ok(())
        } else {
            Err(status)
        }
    }

    fn no_time() -> CMTime {
        CMTime {
            value: 0,
            timescale: 0,
            flags: CMTimeFlags::empty(),
            epoch: 0,
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: flushes and stops the callback, and then gives back the
        // session's share. A callback that drops the encoder has its own.
        unsafe {
            self.session.invalidate();
            drop(Arc::from_raw(self.receive));
        }
    }
}
