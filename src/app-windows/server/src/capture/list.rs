//! What the window server lists on the screen, and how fine its pixels are.

use objc2::rc::Retained;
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

fn number(dict: &NSDictionary<NSString, AnyObject>, key: &CFString) -> Option<Retained<NSNumber>> {
    let key: &NSString = toll_free(key);
    dict.objectForKey(key)?.downcast::<NSNumber>().ok()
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
    for dict in array {
        let (Some(id), Some(pid), Some(layer)) = (
            number(&dict, unsafe { kCGWindowNumber }),
            number(&dict, unsafe { kCGWindowOwnerPID }),
            number(&dict, unsafe { kCGWindowLayer }),
        ) else {
            continue;
        };
        // A window made fully transparent is there to catch the pointer,
        // not to be seen.
        let alpha = number(&dict, unsafe { kCGWindowAlpha });
        if alpha.is_some_and(|a| a.doubleValue() <= 0.0) {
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
                .and_then(|v| v.downcast_ref::<NSNumber>().map(NSNumber::doubleValue))
                .unwrap_or(0.0)
        };
        let title_key: &NSString = toll_free(unsafe { kCGWindowName });
        let title = dict
            .objectForKey(title_key)
            .and_then(|v| v.downcast_ref::<NSString>().map(ToString::to_string))
            .unwrap_or_default();
        out.push(Listed {
            id: id.unsignedIntValue(),
            pid: pid.intValue(),
            layer: layer.longLongValue(),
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
    let points = u32::try_from(CGDisplayMode::width(mode.as_deref()));
    let pixels = u32::try_from(CGDisplayMode::pixel_width(mode.as_deref()));
    match (points, pixels) {
        (Ok(points @ 1..), Ok(pixels @ 1..)) => f64::from(pixels) / f64::from(points),
        _ => 1.0,
    }
}
