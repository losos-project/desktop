//! Encoded pictures in the framing any decoder takes.

use std::ptr::{self, NonNull};

use objc2::runtime::AnyObject;
use objc2_core_media::{
    kCMSampleAttachmentKey_NotSync, CMSampleBuffer,
    CMVideoFormatDescriptionGetH264ParameterSetAtIndex,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};

use crate::capture::toll_free;

/// An encoded picture as H.264 Annex B, start codes before each NAL unit
/// and the parameter sets before a keyframe, and whether it is one.
/// VideoToolbox gives length-prefixed units with the parameter sets kept
/// aside in the format description.
pub(super) fn annex_b(sample: &CMSampleBuffer) -> Option<(Vec<u8>, bool)> {
    const START: [u8; 4] = [0, 0, 0, 1];
    let keyframe = unsafe { sample.sample_attachments_array(false) }
        .and_then(|a| {
            let a: &NSArray<NSDictionary<NSString, AnyObject>> = toll_free(&*a);
            let key: &NSString = toll_free(unsafe { kCMSampleAttachmentKey_NotSync });
            a.firstObject().map(|d| {
                d.objectForKey(key)
                    .is_none_or(|v| v.downcast_ref::<NSNumber>().is_some_and(|n| !n.boolValue()))
            })
        })
        .unwrap_or(true);
    let mut out = Vec::new();
    if keyframe {
        let description = unsafe { sample.format_description() }?;
        let mut count = 0usize;
        unsafe {
            CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                &description,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                &raw mut count,
                ptr::null_mut(),
            );
        }
        for i in 0..count {
            let mut set: *const u8 = ptr::null();
            let mut size = 0usize;
            let status = unsafe {
                CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                    &description,
                    i,
                    &raw mut set,
                    &raw mut size,
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            };
            if status == 0 && !set.is_null() {
                out.extend_from_slice(&START);
                out.extend_from_slice(unsafe { std::slice::from_raw_parts(set, size) });
            }
        }
    }
    let block = unsafe { sample.data_buffer() }?;
    let length = unsafe { block.data_length() };
    let mut units = vec![0u8; length];
    let status =
        unsafe { block.copy_data_bytes(0, length, NonNull::new(units.as_mut_ptr().cast())?) };
    if status != 0 {
        return None;
    }
    let mut at = 0;
    while at + 4 <= units.len() {
        let size = u32::from_be_bytes(units[at..at + 4].try_into().unwrap()) as usize;
        at += 4;
        if at + size > units.len() {
            break;
        }
        out.extend_from_slice(&START);
        out.extend_from_slice(&units[at..at + size]);
        at += size;
    }
    Some((out, keyframe))
}
