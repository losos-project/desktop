//! Opening FFmpeg's decoder, on the GPU where it can.

use std::ptr;

use super::H264;
use crate::ffi::{self, AVCodecID, AVHWDeviceType, AVPixelFormat};

impl H264 {
    /// A decoder, on the GPU when `hardware` is asked for and VA-API opens.
    ///
    /// # Errors
    /// When this FFmpeg has no H.264 decoder, or it does not open.
    pub fn open(hardware: bool) -> Result<Self, String> {
        // SAFETY: it only sets a number. FFmpeg's own chatter about every
        // frame would drown the log.
        unsafe { ffi::av_log_set_level(ffi::AV_LOG_ERROR.cast_signed()) };
        // SAFETY: it only looks in FFmpeg's own table.
        let codec = unsafe { ffi::avcodec_find_decoder(AVCodecID::AV_CODEC_ID_H264) };
        if codec.is_null() {
            return Err("this FFmpeg has no H.264 decoder".into());
        }
        let mut decoder = Self {
            // SAFETY: the codec is FFmpeg's own.
            context: unsafe { ffi::avcodec_alloc_context3(codec) },
            // SAFETY: allocations, owned by `decoder`.
            packet: unsafe { ffi::av_packet_alloc() },
            // SAFETY: as above.
            frame: unsafe { ffi::av_frame_alloc() },
            // SAFETY: as above.
            transferred: unsafe { ffi::av_frame_alloc() },
            scaler: ptr::null_mut(),
            scaler_for: (0, 0, AVPixelFormat::AV_PIX_FMT_NONE),
            hardware: false,
        };
        if decoder.context.is_null()
            || decoder.packet.is_null()
            || decoder.frame.is_null()
            || decoder.transferred.is_null()
        {
            return Err("allocating a decoder".into());
        }
        // SAFETY: just allocated, and nothing else has it.
        let context = unsafe { &mut *decoder.context };
        // Each picture as soon as it is in, no frame held back to look
        // ahead: the stream has no reordered frames to wait for.
        context.flags |= ffi::AV_CODEC_FLAG_LOW_DELAY.cast_signed();
        context.thread_type = ffi::FF_THREAD_SLICE.cast_signed();
        // A window is never more than 64 megapixels; a stream that says
        // it is gets nothing decoded, however small it is on the wire.
        context.max_pixels = 1 << 26;
        decoder.hardware = hardware && Self::use_gpu(context);
        // SAFETY: the context was made for this codec, and has no options.
        let status = unsafe { ffi::avcodec_open2(decoder.context, codec, ptr::null_mut()) };
        if status < 0 {
            return Err(format!(
                "opening the H.264 decoder: {}",
                Self::error(status)
            ));
        }
        Ok(decoder)
    }

    /// Whether VA-API opened, which the context then owns.
    fn use_gpu(context: &mut ffi::AVCodecContext) -> bool {
        let mut device = ptr::null_mut();
        // SAFETY: `device` takes the new device; null means the default one,
        // with no options.
        let status = unsafe {
            ffi::av_hwdevice_ctx_create(
                &raw mut device,
                AVHWDeviceType::AV_HWDEVICE_TYPE_VAAPI,
                ptr::null(),
                ptr::null_mut(),
                0,
            )
        };
        if status < 0 {
            return false;
        }
        context.hw_device_ctx = device;
        context.get_format = Some(Self::pick_format);
        true
    }

    /// FFmpeg's choice of output format: the GPU's when FFmpeg offers it for
    /// this profile and size, and the first one otherwise.
    ///
    /// # Safety
    /// `formats` is an array that ends with `AV_PIX_FMT_NONE`.
    unsafe extern "C" fn pick_format(
        _context: *mut ffi::AVCodecContext,
        formats: *const AVPixelFormat,
    ) -> AVPixelFormat {
        // SAFETY: the first is always there: `AV_PIX_FMT_NONE` if no other.
        let first = unsafe { *formats };
        let mut at = formats;
        loop {
            // SAFETY: nothing up to here was the last.
            match unsafe { *at } {
                AVPixelFormat::AV_PIX_FMT_NONE => return first,
                AVPixelFormat::AV_PIX_FMT_VAAPI => return AVPixelFormat::AV_PIX_FMT_VAAPI,
                // SAFETY: this was not the last, so there is one after it.
                _ => at = unsafe { at.add(1) },
            }
        }
    }
}
