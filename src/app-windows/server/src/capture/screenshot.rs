//! A window's first picture when its stream sends none.
//!
//! A stream that starts on a window that stays still, such as a menu, now
//! and then sends only idle buffers, which carry no picture. The window
//! would stay invisible on the host until it changes, so a single
//! screenshot of the same content is asked for instead.

use macos_calls::screen_capture;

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
        if !screen_capture::Stream::can_take_screenshots() {
            return;
        }
        let window = self.output.window();
        eprintln!("window {window}: no picture from its stream, asking for a screenshot");
        let output = self.output.clone();
        let config = configuration(self.width, self.height, self.source);
        self.capture.screenshot(&config, move |taken| match taken {
            Ok(sample) => output.screenshot(sample),
            Err(e) => eprintln!("window {window}: no screenshot: {e}"),
        });
    }
}
