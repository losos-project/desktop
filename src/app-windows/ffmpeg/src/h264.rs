//! One stream's decoder: video in, and the pictures FFmpeg makes of it.

use std::ffi::{c_char, c_int, CStr};
use std::ptr;

use crate::ffi::{self, AVPixelFormat};

mod convert;
mod open;
mod scale;

pub use convert::Decoded;

/// One stream's decoder. Every picture depends on the ones before it back to
/// a keyframe, so each stream needs its own.
pub struct H264 {
    // Each pointer is null until `open` sets it, valid from then until
    // `drop` frees it, and used by nothing else.
    context: *mut ffi::AVCodecContext,
    packet: *mut ffi::AVPacket,
    frame: *mut ffi::AVFrame,
    /// Where a picture decoded on the GPU is copied down to.
    transferred: *mut ffi::AVFrame,
    scaler: *mut ffi::SwsContext,
    scaler_for: (c_int, c_int, AVPixelFormat),
    hardware: bool,
}

// SAFETY: FFmpeg's decoding context may move between threads; it is only
// ever used from one at a time, by `&mut self`.
unsafe impl Send for H264 {}

/// What FFmpeg keeps to decode the next picture against, which the stream
/// chooses: up to sixteen pictures, more held back, and the one in work.
/// Nothing is kept before the stream has said a size and format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    width: i32,
    height: i32,
    pictures: i32,
    picture_bytes: i32,
}

impl Kept {
    /// The width of each picture.
    #[must_use]
    pub fn width(&self) -> i32 {
        self.width
    }

    /// The height of each picture.
    #[must_use]
    pub fn height(&self) -> i32 {
        self.height
    }

    /// How many pictures there may be.
    #[must_use]
    pub fn pictures(&self) -> i32 {
        self.pictures
    }

    /// What the pixels of one take.
    #[must_use]
    pub fn picture_bytes(&self) -> i32 {
        self.picture_bytes
    }
}

impl H264 {
    /// Whether pictures are decoded on the GPU.
    #[must_use]
    pub fn on_gpu(&self) -> bool {
        self.hardware
    }

    /// What FFmpeg keeps between pictures now.
    #[must_use]
    pub fn kept(&self) -> Kept {
        // SAFETY: the context is open, and no call of FFmpeg's is running.
        let c = unsafe { &*self.context };
        let (width, height) = (c.coded_width, c.coded_height);
        // SAFETY: only arithmetic; a size or format that is none is an error
        // code, below zero.
        let size = unsafe { ffi::av_image_get_buffer_size(c.sw_pix_fmt, width, height, 64) };
        Kept {
            width,
            height,
            pictures: c.refs.max(0) + c.has_b_frames.max(0) + 1,
            picture_bytes: size.max(0),
        }
    }

    /// Gives FFmpeg one message's worth of H.264. Take what it completes
    /// with [`H264::receive`] before the next.
    ///
    /// # Errors
    /// When FFmpeg can't decode it.
    pub fn send(&mut self, data: &[u8]) -> Result<(), String> {
        let size = c_int::try_from(data.len())
            .map_err(|_| format!("decoding: {} bytes are too many", data.len()))?;
        // SAFETY: both are open. The packet points at `data` for this call
        // alone, and is not reference-counted, so FFmpeg copies what it keeps.
        let status = unsafe {
            (*self.packet).data = data.as_ptr().cast_mut();
            (*self.packet).size = size;
            let status = ffi::avcodec_send_packet(self.context, self.packet);
            (*self.packet).data = ptr::null_mut();
            (*self.packet).size = 0;
            status
        };
        if status < 0 {
            return Err(format!("decoding: {}", Self::error(status)));
        }
        Ok(())
    }

    /// The next picture that is complete, if one is.
    ///
    /// # Errors
    /// When the picture can't be copied from the GPU, or is too large, or
    /// FFmpeg has no conversion for it.
    pub fn receive(&mut self) -> Result<Option<Decoded<'_>>, String> {
        // SAFETY: both are open.
        let status = unsafe { ffi::avcodec_receive_frame(self.context, self.frame) };
        if status < 0 {
            // EAGAIN: it wants more input; anything else, nothing more to
            // give either.
            return Ok(None);
        }
        Decoded::new(self).map(Some)
    }

    /// FFmpeg's own words for a status below zero.
    fn error(status: c_int) -> String {
        let mut buffer = [0 as c_char; 128];
        // SAFETY: the buffer has the length it is said to, and FFmpeg ends
        // what it writes with a NUL.
        unsafe {
            ffi::av_strerror(status, buffer.as_mut_ptr(), buffer.len());
            CStr::from_ptr(buffer.as_ptr())
        }
        .to_string_lossy()
        .into_owned()
    }
}

impl Drop for H264 {
    fn drop(&mut self) {
        // SAFETY: each is freed once, and FFmpeg takes null as nothing to do.
        unsafe {
            ffi::sws_freeContext(self.scaler);
            ffi::av_frame_free(&raw mut self.frame);
            ffi::av_frame_free(&raw mut self.transferred);
            ffi::av_packet_free(&raw mut self.packet);
            ffi::avcodec_free_context(&raw mut self.context);
        }
    }
}
