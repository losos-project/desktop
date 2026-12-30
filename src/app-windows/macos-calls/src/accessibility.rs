//! Accessibility: other apps' windows and menus as elements with attributes,
//! which can be read, set and acted on once a person allows it.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2_application_services::{
    kAXTrustedCheckOptionPrompt, AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
    AXUIElement, AXValue, AXValueType,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGSize,
};

// The window server's number for an element. It is private, and every window
// manager for macOS (Rectangle, yabai, AltTab) relies on it, for want of any
// public way to do the same.
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn _AXUIElementGetWindow(element: &AXUIElement, window: *mut u32) -> AXError;
}

/// A person's permission for this program to use Accessibility.
pub struct Permission;

impl Permission {
    /// Whether the program has it.
    #[must_use]
    pub fn is_given() -> bool {
        // SAFETY: it takes nothing.
        unsafe { AXIsProcessTrusted() }
    }

    /// Has macOS ask the person for it, which it does once per
    /// program. Says nothing about the answer, which comes later.
    pub fn ask() {
        // SAFETY: a name that the framework sets before anything can run.
        let prompt = unsafe { kAXTrustedCheckOptionPrompt };
        let options =
            CFDictionary::<CFString, CFBoolean>::from_slices(&[prompt], &[CFBoolean::new(true)]);
        // SAFETY: the option's value is a boolean, as it is documented to be.
        unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
    }
}

/// One element: an app, a window, a menu or something in them. Attributes
/// and actions go by Accessibility's own names, such as `AXTitle`.
#[derive(Clone)]
pub struct Element(CFRetained<AXUIElement>);

impl Element {
    /// The app that runs as process `pid`, whether or not there is one.
    #[must_use]
    pub fn application(pid: i32) -> Self {
        // SAFETY: any number may be asked for; one that is no app's makes an
        // element that has nothing.
        Self(unsafe { AXUIElement::new_application(pid) })
    }

    /// The window server's number for a window's element.
    #[must_use]
    pub fn window_number(&self) -> Option<u32> {
        let mut number = 0;
        // SAFETY: the number is written during the call, if at all.
        let error = unsafe { _AXUIElementGetWindow(&self.0, &raw mut number) };
        (error == AXError::Success).then_some(number)
    }

    fn attribute(&self, name: &str) -> Option<CFRetained<CFType>> {
        let mut value: *const CFType = ptr::null();
        // SAFETY: the value is written during the call, if at all.
        let error = unsafe {
            self.0
                .copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value))
        };
        if error != AXError::Success {
            return None;
        }
        // SAFETY: what is copied is the caller's to release.
        NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
    }

    /// An attribute that is text.
    #[must_use]
    pub fn text(&self, attribute: &str) -> Option<String> {
        self.attribute(attribute)?
            .downcast_ref::<CFString>()
            .map(ToString::to_string)
    }

    /// An attribute that is yes or no.
    #[must_use]
    pub fn flag(&self, attribute: &str) -> Option<bool> {
        self.attribute(attribute)?
            .downcast_ref::<CFBoolean>()
            .map(CFBoolean::as_bool)
    }

    /// An attribute that is a whole number.
    #[must_use]
    pub fn number(&self, attribute: &str) -> Option<i64> {
        self.attribute(attribute)?
            .downcast_ref::<CFNumber>()?
            .as_i64()
    }

    /// An attribute that is another element.
    #[must_use]
    pub fn element(&self, attribute: &str) -> Option<Self> {
        self.attribute(attribute)?.downcast().ok().map(Self)
    }

    /// An attribute that is a list of elements: none when it is not there.
    #[must_use]
    pub fn elements(&self, attribute: &str) -> Vec<Self> {
        let Some(value) = self.attribute(attribute) else {
            return Vec::new();
        };
        let Some(array) = value.downcast_ref::<CFArray>() else {
            return Vec::new();
        };
        // SAFETY: Accessibility sends CoreFoundation objects between
        // programs, and nothing else.
        let array: &CFArray<CFType> = unsafe { array.cast_unchecked() };
        array
            .iter()
            .filter_map(|item| item.downcast().ok().map(Self))
            .collect()
    }

    /// Sets an attribute that is yes or no, if the app lets it be set.
    pub fn set_flag(&self, attribute: &str, value: bool) {
        self.set(attribute, CFBoolean::new(value));
    }

    /// Sets an attribute that is a place on all displays, in points.
    pub fn set_point(&self, attribute: &str, mut point: CGPoint) {
        let point = NonNull::from(&mut point).cast::<c_void>();
        // SAFETY: it points at a CGPoint, which is copied.
        if let Some(value) = unsafe { AXValue::new(AXValueType::CGPoint, point) } {
            self.set(attribute, &value);
        }
    }

    /// Sets an attribute that is a size, in points.
    pub fn set_size(&self, attribute: &str, mut size: CGSize) {
        let size = NonNull::from(&mut size).cast::<c_void>();
        // SAFETY: it points at a CGSize, which is copied.
        if let Some(value) = unsafe { AXValue::new(AXValueType::CGSize, size) } {
            self.set(attribute, &value);
        }
    }

    fn set(&self, attribute: &str, value: &CFType) {
        // SAFETY: both are whole objects, and the app refuses a value of
        // another type than the attribute's.
        unsafe {
            self.0
                .set_attribute_value(&CFString::from_str(attribute), value)
        };
    }

    /// Does what a person could do with the element, such as `AXPress`.
    ///
    /// # Errors
    /// Accessibility's own word for why it did not happen.
    pub fn perform(&self, action: &str) -> Result<(), String> {
        // SAFETY: both are whole objects.
        let error = unsafe { self.0.perform_action(&CFString::from_str(action)) };
        if error == AXError::Success {
            Ok(())
        } else {
            Err(format!("{error:?}"))
        }
    }
}
