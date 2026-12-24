//! From the picture FFmpeg decoded to the pixels a buffer holds.

use std::ffi::c_int;
use std::ptr;

use super::ffi::{self, AVColorRange, AVPixelFormat};
use super::{error, Decoder};
use crate::frames::Picture;

/// libswscale's bilinear filter. FFmpeg 8's headers declare its flags as an
/// enum, which bindgen names differently from FFmpeg 7's macros; the value
/// is the same in both.
const SWS_BILINEAR: c_int = 2;

impl Decoder {
    /// The picture FFmpeg has just decoded, or nothing when there is no
    /// memory left to keep it: the next one is tried again.
    pub(super) unsafe fn convert(&mut self) -> Result<Option<Picture>, String> {
        unsafe {
            let mut source = self.frame;
            if AVPixelFormat((*source).format as _) == AVPixelFormat::AV_PIX_FMT_VAAPI {
                ffi::av_frame_unref(self.transferred);
                let status = ffi::av_hwframe_transfer_data(self.transferred, source, 0);
                if status < 0 {
                    return Err(format!("copying a picture from the GPU: {}", error(status)));
                }
                source = self.transferred;
            }
            let (width, height) = ((*source).width, (*source).height);
            let format = AVPixelFormat((*source).format as _);
            if width <= 0
                || height <= 0
                || width > 16384
                || height > 16384
                || i64::from(width) * i64::from(height) > 1 << 26
            {
                return Err(format!("a picture of {width}x{height} is too large"));
            }
            if self.scaler.is_null() || self.scaler_for != (width, height, format) {
                ffi::sws_freeContext(self.scaler);
                self.scaler = ffi::sws_getContext(
                    width,
                    height,
                    format,
                    width,
                    height,
                    AVPixelFormat::AV_PIX_FMT_BGR0,
                    SWS_BILINEAR,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null(),
                );
                if self.scaler.is_null() {
                    return Err(format!("no conversion from {format:?} to BGRX"));
                }
                // The guest encodes in BT.709, as screens are; swscale's
                // default would be the older BT.601's colours.
                let full = (*source).color_range == AVColorRange::AVCOL_RANGE_JPEG;
                let bt709 = ffi::sws_getCoefficients(ffi::SWS_CS_ITU709 as c_int);
                ffi::sws_setColorspaceDetails(
                    self.scaler,
                    bt709,
                    c_int::from(full),
                    bt709,
                    1,
                    0,
                    1 << 16,
                    1 << 16,
                );
                self.scaler_for = (width, height, format);
            }
            // swscale's SIMD code writes whole vectors, past the end of a
            // row whose width is not a multiple of them, and so past the
            // end of the last row: FFmpeg 6 overran the buffer and
            // corrupted the heap. Rows of a multiple of 64 bytes and one
            // spare row leave it room.
            let stride = (width as usize * 4).next_multiple_of(64);
            let size = stride * height as usize;
            let Some(share) = self.memory.reserve(size + stride) else {
                eprintln!("app-windows: no memory left for a picture of {width}x{height}");
                return Ok(None);
            };
            let mut pixels = vec![0u8; size + stride];
            let destination = [
                pixels.as_mut_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            ];
            let strides = [stride as c_int, 0, 0, 0];
            ffi::sws_scale(
                self.scaler,
                (*source).data.as_ptr() as *const *const u8,
                (*source).linesize.as_ptr(),
                0,
                height,
                destination.as_ptr(),
                strides.as_ptr(),
            );
            pixels.truncate(size);
            Ok(Some(Picture {
                width: width as u32,
                height: height as u32,
                stride,
                pixels,
                _share: share,
            }))
        }
    }
}
