//! How a stream or a screenshot draws its picture.

use objc2::rc::Retained;
use objc2::sel;
use objc2_core_foundation::CGRect;
use objc2_core_media::{CMTime, CMTimeFlags};
use objc2_core_video::kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange;
use objc2_foundation::NSObjectProtocol;
use objc2_screen_capture_kit::SCStreamConfiguration;

/// The pictures to make: NV12, which VideoToolbox encodes without
/// converting, with no pointer and, from macOS 14 on, no window's shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Configuration {
    width: usize,
    height: usize,
    source: Option<CGRect>,
    pictures_per_second: i32,
    queue_depth: isize,
}

impl Configuration {
    /// Pictures of `width` times `height` pixels, at most
    /// `pictures_per_second` of them. A stream has `queue_depth` pictures;
    /// when all are held it stops sending.
    #[must_use]
    pub fn new(width: usize, height: usize, pictures_per_second: i32, queue_depth: isize) -> Self {
        Self {
            width,
            height,
            source: None,
            pictures_per_second,
            queue_depth,
        }
    }

    /// Of these pictures, only the part `source` of the display, in its own
    /// points; all of what is captured when it is `None`.
    #[must_use]
    pub fn cut_to(mut self, source: Option<CGRect>) -> Self {
        self.source = source;
        self
    }

    pub(super) fn object(&self) -> Retained<SCStreamConfiguration> {
        // SAFETY: a new object that nothing else has, set to plain values.
        unsafe {
            let config = SCStreamConfiguration::new();
            config.setWidth(self.width);
            config.setHeight(self.height);
            if let Some(source) = self.source {
                config.setSourceRect(source);
            }
            config.setMinimumFrameInterval(CMTime {
                value: 1,
                timescale: self.pictures_per_second,
                flags: CMTimeFlags::Valid,
                epoch: 0,
            });
            config.setPixelFormat(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange);
            config.setShowsCursor(false);
            config.setQueueDepth(self.queue_depth);
            if config.respondsToSelector(sel!(setIgnoreShadowsSingleWindow:)) {
                config.setIgnoreShadowsSingleWindow(true);
            }
            config
        }
    }
}
