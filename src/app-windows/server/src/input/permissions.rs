//! What macOS has to allow before windows show and take input.

use macos_calls::accessibility::Permission;
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};

/// What this program still needs someone to allow, in the words System
/// Settings uses for it.
pub fn missing_permissions() -> Vec<String> {
    let mut missing = Vec::new();
    if !CGPreflightScreenCaptureAccess() {
        missing.push("Screen Recording".to_owned());
    }
    if !Permission::is_given() {
        missing.push("Accessibility".to_owned());
    }
    missing
}

/// Has macOS ask for what is missing, which it does once per program, then
/// says what still is.
pub fn request_permissions() -> Vec<String> {
    if !CGPreflightScreenCaptureAccess() {
        CGRequestScreenCaptureAccess();
    }
    Permission::ask();
    missing_permissions()
}
