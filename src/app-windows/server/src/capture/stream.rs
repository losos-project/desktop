//! One window's ScreenCaptureKit stream: what it captures, and at which size.

use std::sync::Arc;

use app_server_core::{Hub, Tracked};
use app_windows_protocol::WindowInfo;
use macos_calls::screen_capture::{self, Configuration, Display, Window};
use num_traits::ToPrimitive;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

use super::backoff::Backoff;
use super::output::WindowOutput;
use super::FPS;

/// One window's stream and what encodes it.
pub(super) struct Stream {
    pub(super) capture: screen_capture::Stream,
    pub(super) output: Arc<WindowOutput>,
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
            self.capture
                .configure(&configuration(width, height, source));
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

pub(super) fn configuration(width: usize, height: usize, source: Option<CGRect>) -> Configuration {
    // One more than the four it had: the window's latest picture is kept
    // (`WindowOutput::last`), and a stream whose surfaces are all held stops
    // sending.
    Configuration::new(width, height, FPS, 5).cut_to(source)
}

pub(super) fn start(
    hub: &Arc<Hub>,
    window: &Window,
    display: Option<&Display>,
    tracked: &Tracked,
) -> Result<Stream, String> {
    let (width, height) = pixel_size(&tracked.info);
    let output = Arc::new(WindowOutput::new(hub, tracked));
    let display_frame = display.map(Display::frame);
    let source = display_frame.map(|d| cut(&tracked.info, d));
    let capture = screen_capture::Stream::start(
        window,
        display,
        &configuration(width, height, source),
        &format!("window-{}", tracked.info.window),
        output.clone(),
    )?;
    Ok(Stream {
        capture,
        output,
        width,
        height,
        display: display_frame,
        source,
        screenshot: Backoff::new(),
    })
}

pub(super) fn stop(stream: &Stream) {
    stream.capture.stop();
    stream.output.close();
}
