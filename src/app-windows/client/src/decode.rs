//! H.264 to pixels, through FFmpeg: on the GPU's video decoder through
//! VA-API where the host has one, in software otherwise, then converted to
//! the 32-bit BGRX a Wayland shared-memory buffer holds.

use std::ffi::{c_int, CStr};
use std::ptr;

mod convert;

#[allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::all
)]
mod ffi {
    include!(concat!(env!("OUT_DIR"), "/ffmpeg.rs"));
}

use crate::frames::memory::{Memory, Share};
use crate::frames::Picture;
use ffi::{AVCodecID, AVHWDeviceType, AVPixelFormat};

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

/// FFmpeg's choice of output format: the GPU's when it offers it, which it
/// does when the device opened and the GPU decodes this profile and size.
unsafe extern "C" fn pick_format(
    _context: *mut ffi::AVCodecContext,
    formats: *const AVPixelFormat,
) -> AVPixelFormat {
    let mut first = AVPixelFormat::AV_PIX_FMT_NONE;
    let mut at = formats;
    unsafe {
        while *at != AVPixelFormat::AV_PIX_FMT_NONE {
            if *at == AVPixelFormat::AV_PIX_FMT_VAAPI {
                return *at;
            }
            if first == AVPixelFormat::AV_PIX_FMT_NONE && *at != AVPixelFormat::AV_PIX_FMT_VAAPI {
                first = *at;
            }
            at = at.add(1);
        }
    }
    first
}

impl Decoder {
    /// A decoder, on the GPU when `hardware` is asked for and VA-API opens.
    pub fn new(hardware: bool, memory: Memory) -> Result<Self, String> {
        unsafe {
            // FFmpeg's own chatter about every frame would drown the log.
            ffi::av_log_set_level(ffi::AV_LOG_ERROR as c_int);
            let codec = ffi::avcodec_find_decoder(AVCodecID::AV_CODEC_ID_H264);
            if codec.is_null() {
                return Err("this FFmpeg has no H.264 decoder".into());
            }
            let context = ffi::avcodec_alloc_context3(codec);
            if context.is_null() {
                return Err("allocating a decoder".into());
            }
            // Each picture as soon as it is in, no frame held back to look
            // ahead: the stream has no reordered frames to wait for.
            (*context).flags |= ffi::AV_CODEC_FLAG_LOW_DELAY as c_int;
            (*context).thread_type = ffi::FF_THREAD_SLICE as c_int;
            // A window is never more than 64 megapixels; a stream that says
            // it is gets nothing decoded, however small it is on the wire.
            (*context).max_pixels = 1 << 26;
            let mut on_gpu = false;
            if hardware {
                let mut device = ptr::null_mut();
                let status = ffi::av_hwdevice_ctx_create(
                    &mut device,
                    AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI,
                    ptr::null(),
                    ptr::null_mut(),
                    0,
                );
                if status >= 0 {
                    (*context).hw_device_ctx = device;
                    (*context).get_format = Some(pick_format);
                    on_gpu = true;
                }
            }
            let status = ffi::avcodec_open2(context, codec, ptr::null_mut());
            if status < 0 {
                let mut context = context;
                ffi::avcodec_free_context(&mut context);
                return Err(format!("opening the H.264 decoder: {}", error(status)));
            }
            Ok(Decoder {
                context,
                packet: ffi::av_packet_alloc(),
                frame: ffi::av_frame_alloc(),
                transferred: ffi::av_frame_alloc(),
                scaler: ptr::null_mut(),
                scaler_for: (0, 0, AVPixelFormat::AV_PIX_FMT_NONE),
                hardware: on_gpu,
                memory,
                kept: None,
            })
        }
    }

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
        let bytes = i64::from(size.max(0)) + motion;
        let bytes = usize::try_from(bytes).unwrap_or(0) * pictures as usize;
        self.kept = None;
        self.kept = self.memory.reserve(bytes);
        if self.kept.is_none() {
            *self = Decoder::new(self.hardware, self.memory.clone())?;
            return Err(format!("no memory left to decode {width}x{height}"));
        }
        Ok(())
    }

    fn take_in(&mut self, data: &[u8]) -> Result<Option<Picture>, String> {
        unsafe {
            // Not reference-counted, so FFmpeg copies what it keeps.
            (*self.packet).data = data.as_ptr().cast_mut();
            (*self.packet).size = data.len() as c_int;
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
            ffi::av_frame_free(&mut self.frame);
            ffi::av_frame_free(&mut self.transferred);
            ffi::av_packet_free(&mut self.packet);
            ffi::avcodec_free_context(&mut self.context);
        }
    }
}
