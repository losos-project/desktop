//! One picture of what a stream captures, asked for by itself.

use block2::RcBlock;
use objc2::runtime::AnyClass;
use objc2_core_media::CMSampleBuffer;
use objc2_foundation::NSError;
use objc2_screen_capture_kit::SCScreenshotManager;

use super::{Configuration, Sample, Stream};
use crate::callback::Callback;

impl Stream {
    /// Whether this macOS takes screenshots of windows, as 14 and later do.
    #[must_use]
    pub fn can_take_screenshots() -> bool {
        AnyClass::get(c"SCScreenshotManager").is_some()
    }

    /// Asks for one picture, which `taken` gets on a thread of
    /// ScreenCaptureKit's, or its own word for why there is none. A panic
    /// there ends the program. On a macOS that can't, `taken` is not called.
    pub fn screenshot(
        &self,
        configuration: &Configuration,
        taken: impl Fn(Result<Sample, String>) + Send + Sync + 'static,
    ) {
        if !Self::can_take_screenshots() {
            return;
        }
        let block = RcBlock::new(move |sample: *mut CMSampleBuffer, error: *mut NSError| {
            // SAFETY: both are null or valid while the block runs.
            let (sample, error) = unsafe { (sample.as_ref(), error.as_ref()) };
            Callback::run(|| {
                if let Some(error) = error {
                    taken(Err(error.localizedDescription().to_string()));
                }
                if let Some(sample) = sample {
                    taken(Ok(Sample::new(sample)));
                }
            });
        });
        // SAFETY: the class is there, checked above, and the block matches
        // the completion handler's signature.
        unsafe {
            SCScreenshotManager::captureSampleBufferWithFilter_configuration_completionHandler(
                self.filter(),
                &configuration.object(),
                Some(&block),
            );
        }
    }
}
