//! A window's first picture when its stream sends none.
//!
//! A stream that starts on a window that stays still, such as a menu, now
//! and then sends only idle buffers, which carry no picture. The window
//! would stay invisible on the host until it changes, so a single
//! screenshot of the same content is asked for instead.

use block2::RcBlock;
use objc2::runtime::AnyClass;
use objc2_core_media::CMSampleBuffer;
use objc2_foundation::NSError;
use objc2_screen_capture_kit::SCScreenshotManager;

use super::stream::{configuration, Stream};

impl Stream {
    /// Called each tick: asks for a screenshot while there is no picture
    /// yet, less and less often. macOS 13 cannot take one, so there the
    /// window still waits for its stream.
    pub(super) fn first_picture(&mut self) {
        if !self.screenshot.due() || self.output.has_picture() {
            return;
        }
        self.screenshot.again();
        if AnyClass::get(c"SCScreenshotManager").is_none() {
            return;
        }
        let window = self.output.window();
        eprintln!("window {window}: no picture from its stream, asking for a screenshot");
        let output = self.output.clone();
        let taken = RcBlock::new(move |sample: *mut CMSampleBuffer, error: *mut NSError| {
            // SAFETY: both are null or valid while the block runs.
            let (sample, error) = unsafe { (sample.as_ref(), error.as_ref()) };
            if let Some(error) = error {
                eprintln!(
                    "window {window}: no screenshot: {}",
                    error.localizedDescription()
                );
            }
            if let Some(sample) = sample {
                output.screenshot(sample);
            }
        });
        let config = configuration(self.width, self.height, self.source);
        // SAFETY: the class is there, checked above, and the block matches
        // the completion handler's signature.
        unsafe {
            SCScreenshotManager::captureSampleBufferWithFilter_configuration_completionHandler(
                &self.filter,
                &config,
                Some(&taken),
            );
        }
    }
}
