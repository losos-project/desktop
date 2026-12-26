//! H.264 to pixels, through FFmpeg: on the GPU's video decoder through
//! VA-API where the host has one, in software otherwise, then converted to
//! the 32-bit BGRX a Wayland shared-memory buffer holds.

use std::ffi::{c_int, CStr};
use std::ptr;

mod convert;
mod open;

#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::all,
    clippy::pedantic
)]
mod ffi {
    include!(concat!(env!("OUT_DIR"), "/ffmpeg.rs"));
}

use crate::frames::memory::{Memory, Share};
use crate::frames::Picture;
use ffi::AVPixelFormat;

/// One window's decoder. Every picture of a window depends on the ones
/// before it back to a keyframe, so each window has its own.
pub struct Decoder {
    context: *mut ffi::AVCodecContext,
    packet: *mut ffi::AVPacket,
    frame: *mut ffi::AVFrame,
    /// Where a picture decoded on the GPU is copied down to.
    transferred: *mut ffi::AVFrame,
    scaler: *mut ffi::SwsContext,
    scaler_for: (c_int, c_int, AVPixelFormat),
    hardware: bool,
    memory: Memory,
    /// What the pictures FFmpeg keeps to decode the next against take.
    kept: Option<Share>,
}

// SAFETY: FFmpeg's decoding context may move between threads; it is only
// ever used from one at a time, by `&mut self`.
unsafe impl Send for Decoder {}

fn error(code: c_int) -> String {
    let mut buffer = [0 as std::ffi::c_char; 128];
    unsafe {
        ffi::av_strerror(code, buffer.as_mut_ptr(), buffer.len());
        CStr::from_ptr(buffer.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}

impl Decoder {
    /// Whether pictures are decoded on the GPU.
    pub fn on_gpu(&self) -> bool {
        self.hardware
    }

    /// Decodes one message's worth of H.264, and returns the picture it
    /// completes, if it completes one.
    pub fn decode(&mut self, data: &[u8]) -> Result<Option<Picture>, String> {
        let decoded = self.take_in(data);
        // Also after a failure: FFmpeg may have kept a damaged picture.
        self.count_kept()?;
        decoded
    }

    /// Counts what FFmpeg keeps between pictures, which the stream chooses:
    /// up to sixteen to decode against, more held back, and the one being
    /// decoded. When there is no room for them they go, and decoding starts
    /// again from a keyframe.
    fn count_kept(&mut self) -> Result<(), String> {
        let (width, height, pictures, format) = unsafe {
            let c = &*self.context;
            let pictures = c.refs.max(0) + c.has_b_frames.max(0) + 1;
            (c.coded_width, c.coded_height, pictures, c.sw_pix_fmt)
        };
        let size = unsafe { ffi::av_image_get_buffer_size(format, width, height, 64) };
        // Beside each FFmpeg keeps its motion, half a byte for each pixel.
        // Nothing is kept before the stream has said a size and format.
        let motion = i64::from(width) * i64::from(height) / 2;
        let bytes = (i64::from(size.max(0)) + motion).saturating_mul(i64::from(pictures));
        let bytes = usize::try_from(bytes).unwrap_or(0);
        self.kept = None;
        self.kept = self.memory.reserve(bytes);
        if self.kept.is_none() {
            *self = Decoder::new(self.hardware, self.memory.clone())?;
            return Err(format!("no memory left to decode {width}x{height}"));
        }
        Ok(())
    }

    fn take_in(&mut self, data: &[u8]) -> Result<Option<Picture>, String> {
        let size = c_int::try_from(data.len())
            .map_err(|_| format!("decoding: {} bytes are too many", data.len()))?;
        unsafe {
            // Not reference-counted, so FFmpeg copies what it keeps.
            (*self.packet).data = data.as_ptr().cast_mut();
            (*self.packet).size = size;
            let status = ffi::avcodec_send_packet(self.context, self.packet);
            (*self.packet).data = ptr::null_mut();
            (*self.packet).size = 0;
            if status < 0 {
                return Err(format!("decoding: {}", error(status)));
            }
            let mut latest = None;
            loop {
                let status = ffi::avcodec_receive_frame(self.context, self.frame);
                if status < 0 {
                    // EAGAIN: it wants more input; anything else, nothing
                    // more to give either.
                    break;
                }
                latest = self.convert()?;
                ffi::av_frame_unref(self.frame);
            }
            Ok(latest)
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe {
            ffi::sws_freeContext(self.scaler);
            ffi::av_frame_free(&raw mut self.frame);
            ffi::av_frame_free(&raw mut self.transferred);
            ffi::av_packet_free(&raw mut self.packet);
            ffi::avcodec_free_context(&raw mut self.context);
        }
    }
}
