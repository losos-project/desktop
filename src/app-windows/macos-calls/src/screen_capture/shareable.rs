//! What ScreenCaptureKit offers to capture: windows, and displays to cut
//! parts from.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_core_foundation::CGRect;
use objc2_foundation::NSError;
use objc2_screen_capture_kit::{SCDisplay, SCShareableContent, SCWindow};

/// What is shareable, moved to the thread that asked. ScreenCaptureKit's
/// objects are thread-safe; objc2 just cannot know that.
struct Sendable(Option<Retained<SCShareableContent>>);
// SAFETY: see above, and the object never changes.
unsafe impl Send for Sendable {}

/// ScreenCaptureKit's handle on a window, which is what a stream captures.
#[derive(Clone)]
pub struct Window(Retained<SCWindow>);

impl Window {
    pub(super) fn object(&self) -> &SCWindow {
        &self.0
    }
}

/// ScreenCaptureKit's handle on a display.
#[derive(Clone)]
pub struct Display(Retained<SCDisplay>);

impl Display {
    pub(super) fn object(&self) -> &SCDisplay {
        &self.0
    }

    /// Where the display is among all of them, in points.
    #[must_use]
    pub fn frame(&self) -> CGRect {
        // SAFETY: a display's object never changes.
        unsafe { self.0.frame() }
    }
}

/// The windows by the window server's numbers, and the displays.
#[derive(Default)]
pub struct Shareable {
    windows: HashMap<u32, Window>,
    displays: Vec<Display>,
}

impl Shareable {
    /// Asks what there is now, and waits for the answer, up to `patience`:
    /// without Screen Recording there may be none.
    ///
    /// # Errors
    /// ScreenCaptureKit's own word for why it does not say.
    pub fn now(patience: Duration) -> Result<Option<Self>, String> {
        let (tx, rx) = mpsc::channel();
        let block = RcBlock::new(
            move |content: *mut SCShareableContent, error: *mut NSError| {
                // SAFETY: each is null or valid while the block runs.
                let (content, error) = unsafe { (Retained::retain(content), error.as_ref()) };
                // Fails when nobody waits any more.
                let _ = tx.send(match error {
                    Some(error) => Err(error.localizedDescription().to_string()),
                    None => Ok(Sendable(content)),
                });
            },
        );
        // SAFETY: the block has the completion handler's signature.
        unsafe {
            SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
                true, true, &block,
            );
        }
        let Ok(answer) = rx.recv_timeout(patience) else {
            return Ok(None);
        };
        Ok(answer?.0.map(|content| Self::read(&content)))
    }

    /// The on-screen window with this number, unless it is the desktop's.
    #[must_use]
    pub fn window(&self, number: u32) -> Option<&Window> {
        self.windows.get(&number)
    }

    /// Every display, the main one first.
    #[must_use]
    pub fn displays(&self) -> &[Display] {
        &self.displays
    }

    fn read(content: &SCShareableContent) -> Self {
        // SAFETY: the content never changes, nor do its windows.
        let windows = unsafe { content.windows() };
        Self {
            windows: windows
                .iter()
                // SAFETY: as above.
                .map(|w| (unsafe { w.windowID() }, Window(w)))
                .collect(),
            // SAFETY: as above.
            displays: unsafe { content.displays() }.iter().map(Display).collect(),
        }
    }
}
