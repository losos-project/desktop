//! The Objective-C object ScreenCaptureKit hands a stream's pictures to.

use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass};
use objc2_core_foundation::{CFNumber, CFString};
use objc2_core_media::CMSampleBuffer;
use objc2_foundation::{NSError, NSObject};
use objc2_screen_capture_kit::{
    SCStream, SCStreamDelegate, SCStreamFrameInfoStatus, SCStreamOutput, SCStreamOutputType,
};

use crate::callback::Callback;
use crate::core_media::Attachments;
use crate::Picture;

/// What ScreenCaptureKit sends, now and then without a picture.
pub struct Sample {
    status: Option<i64>,
    picture: Option<Picture>,
}

impl Sample {
    pub(super) fn new(sample: &CMSampleBuffer) -> Self {
        // SAFETY: a name the framework sets before anything can run.
        let key: &CFString = unsafe { SCStreamFrameInfoStatus }.as_ref();
        Self {
            status: Attachments::first(sample, key)
                .and_then(|s| s.downcast_ref::<CFNumber>()?.as_i64()),
            // SAFETY: the sample is whole.
            picture: unsafe { sample.image_buffer() }.map(Picture::new),
        }
    }

    /// `SCFrameStatus`: 0 complete, 1 idle, 2 blank, ...
    #[must_use]
    pub fn status(&self) -> Option<i64> {
        self.status
    }

    /// The picture, if there is one.
    #[must_use]
    pub fn into_picture(self) -> Option<Picture> {
        self.picture
    }
}

/// Who a stream's pictures are for. Each is called on a thread of
/// ScreenCaptureKit's; a panic in one ends the program.
pub trait Pictures: Send + Sync + 'static {
    /// The next sample came.
    fn sample(&self, sample: Sample);
    /// The stream could not start.
    fn not_started(&self, error: String);
    /// The stream stopped by itself.
    fn stopped(&self, error: String);
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and Receiver does
    // not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "LososWindowOutput"]
    #[ivars = Arc<dyn Pictures>]
    pub(super) struct Receiver;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for Receiver {}

    // SAFETY: the method has the protocol's own signature.
    unsafe impl SCStreamOutput for Receiver {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn did_output(&self, _stream: &SCStream, sample: &CMSampleBuffer, kind: SCStreamOutputType) {
            if kind == SCStreamOutputType::Screen {
                Callback::run(|| self.ivars().sample(Sample::new(sample)));
            }
        }
    }

    // SAFETY: as above.
    unsafe impl SCStreamDelegate for Receiver {
        #[unsafe(method(stream:didStopWithError:))]
        fn did_stop(&self, _stream: &SCStream, error: &NSError) {
            Callback::run(|| self.ivars().stopped(error.localizedDescription().to_string()));
        }
    }
);

impl Receiver {
    pub(super) fn new(pictures: Arc<dyn Pictures>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(pictures);
        // SAFETY: NSObject's own initialiser, on a new object.
        unsafe { msg_send![super(this), init] }
    }
}
