//! `CoreVideo`'s picture, which ScreenCaptureKit gives and VideoToolbox takes.

use objc2_core_foundation::CFRetained;
use objc2_core_video::{CVImageBuffer, CVPixelBufferGetHeight, CVPixelBufferGetWidth};

/// One picture, whose pixels nobody here reads or changes. A clone is the
/// same picture.
#[derive(Clone)]
pub struct Picture(CFRetained<CVImageBuffer>);

// SAFETY: retaining and releasing are atomic, the size never changes, and
// VideoToolbox may read a picture on any thread.
unsafe impl Send for Picture {}
// SAFETY: as above.
unsafe impl Sync for Picture {}

impl Picture {
    pub(crate) fn new(buffer: CFRetained<CVImageBuffer>) -> Self {
        Self(buffer)
    }

    pub(crate) fn buffer(&self) -> &CVImageBuffer {
        &self.0
    }

    /// The picture's width in pixels.
    #[must_use]
    pub fn width(&self) -> usize {
        CVPixelBufferGetWidth(&self.0)
    }

    /// The picture's height in pixels.
    #[must_use]
    pub fn height(&self) -> usize {
        CVPixelBufferGetHeight(&self.0)
    }
}
