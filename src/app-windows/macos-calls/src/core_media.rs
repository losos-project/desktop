//! What `CoreMedia` attaches to a sample.

use objc2_core_foundation::{CFArray, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_media::CMSampleBuffer;

/// The attachments of a sample.
pub(crate) struct Attachments;

impl Attachments {
    /// The value `sample`'s first attachments have for `key`.
    pub(crate) fn first(sample: &CMSampleBuffer, key: &CFString) -> Option<CFRetained<CFType>> {
        // SAFETY: the sample is whole, and nothing is added to it.
        let all = unsafe { sample.sample_attachments_array(false) }?;
        // SAFETY: CoreMedia keeps a dictionary for each picture of the sample,
        // from names to CoreFoundation objects.
        let all: &CFArray<CFDictionary<CFString, CFType>> = unsafe { all.cast_unchecked() };
        all.get(0)?.get(key)
    }
}
