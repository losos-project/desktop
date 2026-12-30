//! The conversion a decoder keeps from one picture to the next.

use std::ffi::c_int;
use std::ptr;

use super::H264;
use crate::ffi::{self, AVPixelFormat};

/// How swscale makes a pixel of its neighbours. FFmpeg 8's headers declare
/// its flags as an enum, which bindgen names differently from FFmpeg 7's
/// macros; the value is the same in both.
enum Filter {
    Bilinear = 2,
}

impl H264 {
    /// Makes the scaler for pictures of this size and format, unless it is
    /// the one there is.
    pub(super) fn scale_from(
        &mut self,
        picture: (c_int, c_int, AVPixelFormat),
        full_range: bool,
    ) -> Result<(), String> {
        if !self.scaler.is_null() && self.scaler_for == picture {
            return Ok(());
        }
        let (width, height, format) = picture;
        // SAFETY: the old scaler is freed once, as the new one takes its
        // place; null means no filters and no parameters.
        unsafe {
            ffi::sws_freeContext(self.scaler);
            self.scaler = ffi::sws_getContext(
                width,
                height,
                format,
                width,
                height,
                AVPixelFormat::AV_PIX_FMT_BGR0,
                Filter::Bilinear as c_int,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            );
        }
        if self.scaler.is_null() {
            return Err(format!("no conversion from {format:?} to BGRX"));
        }
        // SAFETY: the scaler is not null, and the coefficients are a table
        // of FFmpeg's own. The guest encodes in BT.709, as screens are;
        // swscale's default would be the older BT.601's colours.
        unsafe {
            let bt709 = ffi::sws_getCoefficients(ffi::SWS_CS_ITU709.cast_signed());
            ffi::sws_setColorspaceDetails(
                self.scaler,
                bt709,
                c_int::from(full_range),
                bt709,
                1,
                0,
                1 << 16,
                1 << 16,
            );
        }
        self.scaler_for = picture;
        Ok(())
    }
}
