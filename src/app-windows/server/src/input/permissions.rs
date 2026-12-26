//! What macOS has to allow before windows show and take input.

use objc2_application_services::{
    kAXTrustedCheckOptionPrompt, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
use objc2_core_graphics::{CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};

/// What this program still needs someone to allow, in the words System
/// Settings uses for it.
pub fn missing_permissions() -> Vec<String> {
    let mut missing = Vec::new();
    if !CGPreflightScreenCaptureAccess() {
        missing.push("Screen Recording".to_owned());
    }
    if !unsafe { AXIsProcessTrusted() } {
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
    unsafe {
        let options = CFDictionary::<CFString, CFBoolean>::from_slices(
            &[kAXTrustedCheckOptionPrompt],
            &[CFBoolean::new(true)],
        );
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()));
    }
    missing_permissions()
}
