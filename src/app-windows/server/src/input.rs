//! Input from the host, posted into macOS as if from its own keyboard and
//! mouse (`CGEvent`), and the permissions that takes.

mod keyboard;
mod permissions;
mod pointer;

use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGEvent, CGEventSource, CGEventSourceStateID, CGEventTapLocation};

pub use keyboard::{key, text, Keyboard};
pub use permissions::{missing_permissions, request_permissions};
pub use pointer::PointerState;

fn source() -> Option<CFRetained<CGEventSource>> {
    CGEventSource::new(CGEventSourceStateID::HIDSystemState)
}

fn post(event: Option<CFRetained<CGEvent>>) {
    if let Some(event) = event {
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
}
