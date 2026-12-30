//! One window's ScreenCaptureKit stream: what it captures, and at which size.

use std::sync::Arc;

use app_server_core::{Hub, Tracked};
use app_windows_protocol::WindowInfo;
use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use num_traits::ToPrimitive;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{sel, AllocAnyThread};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_media::{CMTime, CMTimeFlags};
use objc2_core_video::kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange;
use objc2_foundation::{NSArray, NSError, NSObjectProtocol};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCStream, SCStreamConfiguration, SCStreamDelegate,
    SCStreamOutputType, SCWindow,
};

use super::backoff::Backoff;
use super::output::WindowOutput;
use super::FPS;

/// One window's stream and what encodes it.
pub(super) struct Stream {
    capture: Retained<SCStream>,
    pub(super) filter: Retained<SCContentFilter>,
    pub(super) output: Retained<WindowOutput>,
    /// The size in pixels the stream was last configured for.
    pub(super) width: usize,
    pub(super) height: usize,
    /// For a popup, the frame of the display it is cut from and the part
    /// cut, last configured.
    display: Option<CGRect>,
    pub(super) source: Option<CGRect>,
    /// When to ask for a screenshot if there is no picture by then.
    pub(super) screenshot: Backoff,
}

impl Stream {
    /// Has the stream go on at the window's size and place, if they changed.
    pub(super) fn fit(&mut self, info: &WindowInfo) {
        let (width, height) = pixel_size(info);
        let source = self.display.map(|d| cut(info, d));
        if (width, height) != (self.width, self.height) || source != self.source {
            self.width = width;
            self.height = height;
            self.source = source;
            let config = configuration(width, height, source);
            unsafe {
                self.capture
                    .updateConfiguration_completionHandler(&config, None);
            }
        }
    }
}

/// Where a popup is on its display, in the display's own points, and the
/// display's origin among all displays.
fn cut(info: &WindowInfo, display: CGRect) -> CGRect {
    CGRect {
        origin: CGPoint {
            x: info.x - display.origin.x,
            y: info.y - display.origin.y,
        },
        size: CGSize {
            width: info.width,
            height: info.height,
        },
    }
}

/// A window's size in pixels, even, as 4:2:0 video needs.
fn pixel_size(info: &WindowInfo) -> (usize, usize) {
    let even = |v: f64| {
        let pixels = (v * info.scale).round().to_usize().unwrap_or(0);
        pixels.saturating_add(1) & !1
    };
    (even(info.width).max(2), even(info.height).max(2))
}

pub(super) fn configuration(
    width: usize,
    height: usize,
    source: Option<CGRect>,
) -> Retained<SCStreamConfiguration> {
    unsafe {
        let config = SCStreamConfiguration::new();
        config.setWidth(width);
        config.setHeight(height);
        if let Some(source) = source {
            config.setSourceRect(source);
        }
        config.setMinimumFrameInterval(CMTime {
            value: 1,
            timescale: FPS,
            flags: CMTimeFlags::Valid,
            epoch: 0,
        });
        // NV12, which VideoToolbox encodes without converting.
        config.setPixelFormat(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange);
        // The host draws its own pointer over the window.
        config.setShowsCursor(false);
        // One more than the four it had: the window's latest picture is
        // kept (`OutputIvars::last`), and a stream whose surfaces are all
        // held stops sending.
        config.setQueueDepth(5);
        // macOS 14 and later draw a window's shadow into its picture unless
        // told not to; the host draws its own window's edges.
        if config.respondsToSelector(sel!(setIgnoreShadowsSingleWindow:)) {
            config.setIgnoreShadowsSingleWindow(true);
        }
        config
    }
}

pub(super) fn start(
    hub: &Arc<Hub>,
    window: &SCWindow,
    display: Option<&SCDisplay>,
    tracked: &Tracked,
) -> Result<Stream, String> {
    let (width, height) = pixel_size(&tracked.info);
    let output = WindowOutput::new(hub, tracked);
    unsafe {
        let display_frame = display.map(|d| d.frame());
        let source = display_frame.map(|d| cut(&tracked.info, d));
        let filter = match display {
            Some(display) => SCContentFilter::initWithDisplay_includingWindows(
                SCContentFilter::alloc(),
                display,
                &NSArray::from_slice(&[window]),
            ),
            None => {
                SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), window)
            }
        };
        let config = configuration(width, height, source);
        let delegate = ProtocolObject::<dyn SCStreamDelegate>::from_ref(&*output);
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            &filter,
            &config,
            Some(delegate),
        );
        let queue = DispatchQueue::new(&format!("window-{}", tracked.info.window), None);
        stream
            .addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(&*output),
                SCStreamOutputType::Screen,
                Some(&queue),
            )
            .map_err(|e| e.localizedDescription().to_string())?;
        let id = tracked.info.window;
        let started = RcBlock::new(move |error: *mut NSError| {
            if let Some(error) = error.as_ref() {
                eprintln!(
                    "starting capture of window {id}: {}",
                    error.localizedDescription()
                );
            }
        });
        stream.startCaptureWithCompletionHandler(Some(&started));
        Ok(Stream {
            capture: stream,
            filter,
            output,
            width,
            height,
            display: display_frame,
            source,
            screenshot: Backoff::new(),
        })
    }
}

pub(super) fn stop(stream: &Stream) {
    unsafe { stream.capture.stopCaptureWithCompletionHandler(None) };
    stream.output.close();
}

#[allow(dead_code)]
fn unused(_: DispatchRetained<DispatchQueue>) {}
