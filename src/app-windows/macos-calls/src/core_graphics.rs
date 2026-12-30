//! CoreGraphics: the window server's list, and a key event's characters.

use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber,
    kCGWindowOwnerPID, CGEvent, CGWindowListCopyWindowInfo, CGWindowListOption,
};

/// One window as the window server lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ListedWindow {
    id: u32,
    pid: i32,
    layer: i64,
    alpha: Option<f64>,
    frame: CGRect,
    title: String,
}

impl ListedWindow {
    /// The on-screen windows, front to back, less those of the desktop.
    #[must_use]
    pub fn on_screen() -> Vec<Self> {
        let options =
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let Some(windows) = CGWindowListCopyWindowInfo(options, 0) else {
            return Vec::new();
        };
        // SAFETY: CoreGraphics gives a dictionary for each window, from
        // names to CoreFoundation objects.
        let windows: &CFArray<CFDictionary<CFString, CFType>> = unsafe { windows.cast_unchecked() };
        windows.iter().filter_map(|w| Self::read(&w)).collect()
    }

    fn read(window: &CFDictionary<CFString, CFType>) -> Option<Self> {
        // SAFETY: names that CoreGraphics sets before anything can run.
        let (id, pid, layer, alpha, bounds, name) = unsafe {
            (
                kCGWindowNumber,
                kCGWindowOwnerPID,
                kCGWindowLayer,
                kCGWindowAlpha,
                kCGWindowBounds,
                kCGWindowName,
            )
        };
        let whole = |key: &CFString| window.get(key)?.downcast_ref::<CFNumber>()?.as_i64();
        Some(Self {
            id: u32::try_from(whole(id)?).ok()?,
            pid: i32::try_from(whole(pid)?).ok()?,
            layer: whole(layer)?,
            alpha: window
                .get(alpha)
                .and_then(|a| a.downcast_ref::<CFNumber>()?.as_f64()),
            frame: Self::rect(window.get(bounds)?.downcast_ref::<CFDictionary>()?),
            title: window
                .get(name)
                .and_then(|t| t.downcast_ref::<CFString>().map(ToString::to_string))
                .unwrap_or_default(),
        })
    }

    /// The window server's number for it.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.id
    }

    /// The process it belongs to.
    #[must_use]
    pub fn pid(&self) -> i32 {
        self.pid
    }

    /// How far up it is: 0 for an app's normal windows.
    #[must_use]
    pub fn layer(&self) -> i64 {
        self.layer
    }

    /// How much it lets through, 0 being all; `None` when not said.
    #[must_use]
    pub fn alpha(&self) -> Option<f64> {
        self.alpha
    }

    /// Where it is on all displays, in points.
    #[must_use]
    pub fn frame(&self) -> CGRect {
        self.frame
    }

    /// Its title, empty when it has none or macOS does not let on.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    fn rect(bounds: &CFDictionary) -> CGRect {
        // SAFETY: a rectangle's dictionary has names and numbers.
        let bounds: &CFDictionary<CFString, CFType> = unsafe { bounds.cast_unchecked() };
        let side = |name: &str| {
            bounds
                .get(&CFString::from_str(name))
                .and_then(|v| v.downcast_ref::<CFNumber>()?.as_f64())
                .unwrap_or(0.0)
        };
        CGRect {
            origin: CGPoint {
                x: side("X"),
                y: side("Y"),
            },
            size: CGSize {
                width: side("Width"),
                height: side("Height"),
            },
        }
    }
}

/// What a key event types.
pub struct Characters;

impl Characters {
    /// Has `event` type these UTF-16 units, whatever its key is. macOS takes
    /// at most 20 of them.
    pub fn set(event: &CGEvent, units: &[u16]) {
        // SAFETY: the length is the slice's, and CoreGraphics copies it.
        unsafe {
            CGEvent::keyboard_set_unicode_string(Some(event), units.len() as _, units.as_ptr());
        }
    }
}

#[cfg(test)]
mod tests;
