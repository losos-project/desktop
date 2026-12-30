//! What comes out of an encoder.

use std::ptr::{self, NonNull};

use objc2_core_foundation::CFBoolean;
use objc2_core_media::{
    kCMSampleAttachmentKey_NotSync, CMFormatDescription, CMSampleBuffer,
    CMVideoFormatDescriptionGetH264ParameterSetAtIndex,
};

use crate::core_media::Attachments;

/// One encoded picture, in the parts VideoToolbox keeps it in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encoded {
    keyframe: bool,
    parameter_sets: Vec<Vec<u8>>,
    units: Vec<u8>,
    micros: i64,
}

impl Encoded {
    /// Copies the parts of a sample, if it has them all.
    pub(super) fn new(sample: &CMSampleBuffer) -> Option<Self> {
        // SAFETY: a name the framework sets before anything can run.
        let key = unsafe { kCMSampleAttachmentKey_NotSync };
        let keyframe = Attachments::first(sample, key)
            .is_none_or(|v| v.downcast_ref::<CFBoolean>().is_some_and(|n| !n.as_bool()));
        let mut parameter_sets = Vec::new();
        if keyframe {
            // SAFETY: the sample is whole, as it is below.
            parameter_sets = Self::sets(&*unsafe { sample.format_description() }?);
        }
        // SAFETY: as above.
        let block = unsafe { sample.data_buffer() }?;
        // SAFETY: the block is whole.
        let length = unsafe { block.data_length() };
        let mut units = vec![0u8; length];
        // SAFETY: `units` has room for `length` bytes.
        let status =
            unsafe { block.copy_data_bytes(0, length, NonNull::new(units.as_mut_ptr().cast())?) };
        if status != 0 {
            return None;
        }
        Some(Self {
            keyframe,
            parameter_sets,
            units,
            // SAFETY: as above.
            micros: unsafe { sample.presentation_time_stamp() }.value,
        })
    }

    /// Whether it can be decoded without the pictures before it.
    #[must_use]
    pub fn is_keyframe(&self) -> bool {
        self.keyframe
    }

    /// What a decoder has to know first, with a keyframe alone: the sets as
    /// NAL units without a frame around them.
    #[must_use]
    pub fn parameter_sets(&self) -> &[Vec<u8>] {
        &self.parameter_sets
    }

    /// The picture's NAL units, a length of four bytes before each, the
    /// highest first.
    #[must_use]
    pub fn units(&self) -> &[u8] {
        &self.units
    }

    /// When it was, as it was given to the encoder.
    #[must_use]
    pub fn micros(&self) -> i64 {
        self.micros
    }

    fn sets(description: &CMFormatDescription) -> Vec<Vec<u8>> {
        let mut count = 0usize;
        // SAFETY: only the count is asked for; the rest may be null.
        unsafe {
            CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                description,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                &raw mut count,
                ptr::null_mut(),
            );
        }
        (0..count)
            .filter_map(|i| {
                let mut set: *const u8 = ptr::null();
                let mut size = 0usize;
                // SAFETY: both are written during the call, if at all.
                let status = unsafe {
                    CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                        description,
                        i,
                        &raw mut set,
                        &raw mut size,
                        ptr::null_mut(),
                        ptr::null_mut(),
                    )
                };
                if status != 0 || set.is_null() {
                    return None;
                }
                // SAFETY: the set is the description's, which outlives this.
                Some(unsafe { std::slice::from_raw_parts(set, size) }.to_vec())
            })
            .collect()
    }
}
