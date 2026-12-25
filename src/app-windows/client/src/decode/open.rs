//! Opening FFmpeg's decoder, on the GPU where it can.

use std::ptr;

use super::ffi::{self, AVCodecID, AVHWDeviceType, AVPixelFormat};
use super::{error, Decoder};
use crate::frames::memory::Memory;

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
            ffi::av_log_set_level(ffi::AV_LOG_ERROR.cast_signed());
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
            (*context).flags |= ffi::AV_CODEC_FLAG_LOW_DELAY.cast_signed();
            (*context).thread_type = ffi::FF_THREAD_SLICE.cast_signed();
            // A window is never more than 64 megapixels; a stream that says
            // it is gets nothing decoded, however small it is on the wire.
            (*context).max_pixels = 1 << 26;
            let mut on_gpu = false;
            if hardware {
                let mut device = ptr::null_mut();
                let status = ffi::av_hwdevice_ctx_create(
                    &raw mut device,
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
                ffi::avcodec_free_context(&raw mut context);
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
}
