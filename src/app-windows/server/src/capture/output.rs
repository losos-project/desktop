//! What ScreenCaptureKit hands a window's pictures to.

mod pictures;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use app_server_core::{Hub, Tracked};
use objc2::rc::Retained;
use objc2::runtime::NSObjectProtocol;
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass};
use objc2_core_foundation::CFRetained;
use objc2_core_media::CMSampleBuffer;
use objc2_foundation::{NSError, NSObject};
use objc2_screen_capture_kit::{SCStream, SCStreamDelegate, SCStreamOutput, SCStreamOutputType};

use super::encoder::Encoder;

pub struct OutputIvars {
    window: u32,
    hub: Arc<Hub>,
    keyframe: Arc<AtomicBool>,
    encoder: Mutex<Option<Encoder>>,
    epoch: Instant,
    /// The window's latest picture. ScreenCaptureKit sends nothing while a
    /// window stays the same, so a keyframe asked for then is made from it.
    last: Mutex<Option<Last>>,
    /// Set once the stream was told to stop: a screenshot may still come.
    closed: AtomicBool,
    /// Buffers ScreenCaptureKit has sent, for the log to say what the first
    /// few were.
    samples: AtomicU32,
}

#[derive(Clone)]
struct Last {
    image: CFRetained<objc2_core_video::CVImageBuffer>,
    at: Instant,
    /// Whether it has been pushed out of the encoder since it came.
    flushed: bool,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and WindowOutput
    // does not implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "LososWindowOutput"]
    #[ivars = OutputIvars]
    pub(super) struct WindowOutput;

    unsafe impl NSObjectProtocol for WindowOutput {}

    unsafe impl SCStreamOutput for WindowOutput {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn did_output(
            &self,
            _stream: &SCStream,
            sample: &CMSampleBuffer,
            kind: SCStreamOutputType,
        ) {
            if kind == SCStreamOutputType::Screen {
                self.picture(sample);
            }
        }
    }

    unsafe impl SCStreamDelegate for WindowOutput {
        #[unsafe(method(stream:didStopWithError:))]
        fn did_stop(&self, _stream: &SCStream, error: &NSError) {
            eprintln!(
                "capture of window {} stopped: {}",
                self.ivars().window,
                error.localizedDescription()
            );
        }
    }
);

impl WindowOutput {
    pub(super) fn new(hub: &Arc<Hub>, tracked: &Tracked) -> Retained<Self> {
        let this = Self::alloc().set_ivars(OutputIvars {
            window: tracked.info.window,
            hub: hub.clone(),
            keyframe: tracked.keyframe.clone(),
            encoder: Mutex::new(None),
            epoch: Instant::now(),
            last: Mutex::new(None),
            closed: AtomicBool::new(false),
            samples: AtomicU32::new(0),
        });
        unsafe { msg_send![super(this), init] }
    }

    /// Drops the encoder, once the stream has been told to stop.
    pub(super) fn close(&self) {
        self.ivars().closed.store(true, Ordering::Relaxed);
        self.ivars().encoder.lock().unwrap().take();
    }

    pub(super) fn window(&self) -> u32 {
        self.ivars().window
    }

    pub(super) fn has_picture(&self) -> bool {
        self.ivars().last.lock().unwrap().is_some()
    }
}
