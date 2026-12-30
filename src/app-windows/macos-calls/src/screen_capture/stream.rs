//! A stream of one window, alone or cut from its display.

use std::cell::Cell;
use std::sync::Arc;

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::AllocAnyThread;
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{SCContentFilter, SCStream, SCStreamDelegate, SCStreamOutputType};

use super::receiver::Receiver;
use super::{Configuration, Display, Pictures, Window};
use crate::callback::Callback;

/// A stream, which goes on until [`Stream::stop`] or until it is dropped.
pub struct Stream {
    capture: Retained<SCStream>,
    filter: Retained<SCContentFilter>,
    /// The stream's delegate, which it need not keep alive itself.
    receiver: Retained<Receiver>,
    stopped: Cell<bool>,
}

impl Stream {
    /// Streams `window` whole, or cut from `display`, to `pictures`, on a
    /// queue of the stream's own that is called `queue`.
    ///
    /// # Errors
    /// Why it takes no output. [`Pictures::not_started`] tells the rest.
    pub fn start(
        window: &Window,
        display: Option<&Display>,
        configuration: &Configuration,
        queue: &str,
        pictures: Arc<dyn Pictures>,
    ) -> Result<Self, String> {
        let receiver = Receiver::new(pictures.clone());
        // SAFETY: the window and the display are ScreenCaptureKit's own.
        let filter = unsafe {
            match display {
                Some(display) => SCContentFilter::initWithDisplay_includingWindows(
                    SCContentFilter::alloc(),
                    display.object(),
                    &NSArray::from_slice(&[window.object()]),
                ),
                None => SCContentFilter::initWithDesktopIndependentWindow(
                    SCContentFilter::alloc(),
                    window.object(),
                ),
            }
        };
        let delegate = ProtocolObject::<dyn SCStreamDelegate>::from_ref(&*receiver);
        // SAFETY: whole objects, and `stop` keeps the delegate until the
        // stream has stopped.
        let capture = unsafe {
            SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                &filter,
                &configuration.object(),
                Some(delegate),
            )
        };
        let queue = DispatchQueue::new(queue, None);
        // SAFETY: the receiver may be called on any thread, as `Pictures` is.
        unsafe {
            capture.addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(&*receiver),
                SCStreamOutputType::Screen,
                Some(&queue),
            )
        }
        .map_err(|e| e.localizedDescription().to_string())?;
        let started = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: null or valid while the block runs.
            if let Some(error) = unsafe { error.as_ref() } {
                Callback::run(|| pictures.not_started(error.localizedDescription().to_string()));
            }
        });
        // SAFETY: the block has the completion handler's signature, and may
        // be called on any thread, as `Pictures` is.
        unsafe { capture.startCaptureWithCompletionHandler(Some(&started)) };
        Ok(Self {
            capture,
            filter,
            receiver,
            stopped: Cell::new(false),
        })
    }

    pub(super) fn filter(&self) -> &SCContentFilter {
        &self.filter
    }

    /// Has the stream go on with other pictures.
    pub fn configure(&self, configuration: &Configuration) {
        // SAFETY: whole objects, and nobody waits for the answer.
        unsafe {
            self.capture
                .updateConfiguration_completionHandler(&configuration.object(), None);
        }
    }

    /// Tells the stream to stop. Pictures on their way may still come.
    pub fn stop(&self) {
        if self.stopped.replace(true) {
            return;
        }
        let receiver = self.receiver.clone();
        let stopped = RcBlock::new(move |_error: *mut NSError| {
            // Until now, so that the stream never calls one that is gone.
            let _ = &receiver;
        });
        // SAFETY: the block has the completion handler's signature, and the
        // receiver may be released on any thread, as `Pictures` may.
        unsafe {
            self.capture
                .stopCaptureWithCompletionHandler(Some(&stopped));
        };
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop();
    }
}
