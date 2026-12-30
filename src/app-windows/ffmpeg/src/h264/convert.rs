//! From the picture FFmpeg decoded to the pixels a buffer holds.

use std::ptr;

use super::H264;
use crate::ffi::{self, AVColorRange, AVPixelFormat};

/// A picture that is complete, until the next one is asked for.
pub struct Decoded<'a> {
    decoder: &'a mut H264,
    /// The decoder's frame that has the pixels in this machine's memory.
    source: *mut ffi::AVFrame,
    width: u32,
    height: u32,
}

impl<'a> Decoded<'a> {
    /// The picture in the decoder's frame, ready to be converted.
    pub(super) fn new(decoder: &'a mut H264) -> Result<Self, String> {
        // Made first, so that a failure below lets go of the frame.
        let mut picture = Self {
            source: decoder.frame,
            decoder,
            width: 0,
            height: 0,
        };
        picture.copy_from_gpu()?;
        // SAFETY: a frame of the decoder's, which is borrowed.
        let source = unsafe { &*picture.source };
        let (width, height) = (source.width, source.height);
        let format = AVPixelFormat(source.format as _);
        let full_range = source.color_range == AVColorRange::AVCOL_RANGE_JPEG;
        // A size below nothing counts as none.
        let columns = u32::try_from(width).unwrap_or(0);
        let rows = u32::try_from(height).unwrap_or(0);
        if !(1..=16384).contains(&columns)
            || !(1..=16384).contains(&rows)
            || columns * rows > 1 << 26
        {
            return Err(format!("a picture of {width}x{height} is too large"));
        }
        (picture.width, picture.height) = (columns, rows);
        picture
            .decoder
            .scale_from((width, height, format), full_range)?;
        Ok(picture)
    }

    /// Copies a picture the GPU decoded down to this machine's memory.
    fn copy_from_gpu(&mut self) -> Result<(), String> {
        // SAFETY: the decoder's own frame.
        let format = AVPixelFormat(unsafe { (*self.source).format } as _);
        if format != AVPixelFormat::AV_PIX_FMT_VAAPI {
            return Ok(());
        }
        let transferred = self.decoder.transferred;
        // SAFETY: two frames of the decoder's, one of them emptied first.
        let status = unsafe {
            ffi::av_frame_unref(transferred);
            ffi::av_hwframe_transfer_data(transferred, self.source, 0)
        };
        if status < 0 {
            return Err(format!(
                "copying a picture from the GPU: {}",
                H264::error(status)
            ));
        }
        self.source = transferred;
        Ok(())
    }

    /// The picture's width in pixels, up to 16384.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The picture's height in pixels, up to 16384.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The bytes from one row to the next, a multiple of 64.
    #[must_use]
    pub fn stride(&self) -> usize {
        self.row_bytes() as usize
    }

    /// The bytes a buffer for [`Decoded::write_bgrx`] needs: the picture and
    /// one spare row.
    #[must_use]
    pub fn buffer_len(&self) -> usize {
        // swscale's SIMD code writes whole vectors, past the end of a row
        // whose width is not a multiple of them, and so past the end of the
        // last row: FFmpeg 6 overran the buffer and corrupted the heap.
        self.stride() * (self.height as usize + 1)
    }

    fn row_bytes(&self) -> u32 {
        (self.width * 4).next_multiple_of(64)
    }

    /// Writes the picture as rows of [`Decoded::stride`] bytes, four for each
    /// pixel in B, G, R, X order.
    ///
    /// # Errors
    /// When `pixels` is shorter than [`Decoded::buffer_len`].
    pub fn write_bgrx(self, pixels: &mut [u8]) -> Result<(), String> {
        let needed = self.buffer_len();
        if pixels.len() < needed {
            return Err(format!(
                "a buffer of {} bytes, but the picture needs {needed}",
                pixels.len()
            ));
        }
        let destination = [
            pixels.as_mut_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        ];
        let strides = [self.row_bytes().cast_signed(), 0, 0, 0];
        // SAFETY: the scaler was made for this size and format in `new`, the
        // source is a whole picture of them, and `pixels` has room for every
        // row and what the last one's vectors write past it.
        unsafe {
            ffi::sws_scale(
                self.decoder.scaler,
                (*self.source).data.as_ptr().cast::<*const u8>(),
                (*self.source).linesize.as_ptr(),
                0,
                self.height.cast_signed(),
                destination.as_ptr(),
                strides.as_ptr(),
            );
        }
        Ok(())
    }
}

impl Drop for Decoded<'_> {
    fn drop(&mut self) {
        // SAFETY: the decoder's frame, which nothing reads after this.
        unsafe { ffi::av_frame_unref(self.decoder.frame) };
    }
}
