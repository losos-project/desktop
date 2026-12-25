//! What the window server lists on the screen, and how fine its pixels are.

use objc2::runtime::AnyObject;
use objc2_core_foundation::CFString;
use objc2_core_graphics::{
    kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber,
    kCGWindowOwnerPID, CGDisplayCopyDisplayMode, CGDisplayMode, CGMainDisplayID,
    CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};

use super::toll_free;

/// One window as the window server lists it.
pub(super) struct Listed {
    pub(super) id: u32,
    pub(super) pid: i32,
    pub(super) layer: i64,
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) title: String,
}

fn number(dict: &NSDictionary<NSString, AnyObject>, key: &CFString) -> Option<f64> {
    let key: &NSString = toll_free(key);
    let value = dict.objectForKey(key)?;
    let number = value.downcast_ref::<NSNumber>()?;
    Some(number.doubleValue())
}

/// The on-screen windows, front to back.
pub(super) fn list() -> Vec<Listed> {
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(array) = CGWindowListCopyWindowInfo(options, 0) else {
        return Vec::new();
    };
    let array: &NSArray<NSDictionary<NSString, AnyObject>> = toll_free(&*array);
    let mut out = Vec::new();
    for dict in array.iter() {
        let (Some(id), Some(pid), Some(layer)) = (
            number(&dict, unsafe { kCGWindowNumber }),
            number(&dict, unsafe { kCGWindowOwnerPID }),
            number(&dict, unsafe { kCGWindowLayer }),
        ) else {
            continue;
        };
        // A window made fully transparent is there to catch the pointer,
        // not to be seen.
        if number(&dict, unsafe { kCGWindowAlpha }).unwrap_or(1.0) <= 0.0 {
            continue;
        }
        let bounds: &NSString = toll_free(unsafe { kCGWindowBounds });
        let Some(bounds) = dict.objectForKey(bounds) else {
            continue;
        };
        let Some(bounds) = bounds.downcast_ref::<NSDictionary>() else {
            continue;
        };
        let bounds: &NSDictionary<NSString, AnyObject> = toll_free(bounds);
        let field = |name: &str| {
            bounds
                .objectForKey(&NSString::from_str(name))
                .and_then(|v| v.downcast_ref::<NSNumber>().map(|n| n.doubleValue()))
                .unwrap_or(0.0)
        };
        let title_key: &NSString = toll_free(unsafe { kCGWindowName });
        let title = dict
            .objectForKey(title_key)
            .and_then(|v| v.downcast_ref::<NSString>().map(|s| s.to_string()))
            .unwrap_or_default();
        out.push(Listed {
            id: id as u32,
            pid: pid as i32,
            layer: layer as i64,
            x: field("X"),
            y: field("Y"),
            width: field("Width"),
            height: field("Height"),
            title,
        });
    }
    out
}

/// Pixels per point on the main display: 2 on a Retina Mac, 1 in a
/// machine's virtual display.
pub(super) fn scale() -> f64 {
    let mode = CGDisplayCopyDisplayMode(CGMainDisplayID());
    let points = CGDisplayMode::width(mode.as_deref());
    let pixels = CGDisplayMode::pixel_width(mode.as_deref());
    if points == 0 || pixels == 0 {
        1.0
    } else {
        pixels as f64 / points as f64
    }
}
