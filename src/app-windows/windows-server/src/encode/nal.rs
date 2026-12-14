//! Reading Annex B data.

use windows::Win32::Media::MediaFoundation::{IMFTransform, MF_MT_MPEG_SEQUENCE_HEADER};

/// The SPS and PPS in the output type, as Annex B. Empty when the encoder
/// has not published them.
pub(super) fn sequence_header(transform: &IMFTransform) -> Vec<u8> {
    unsafe {
        let Ok(kind) = transform.GetOutputCurrentType(0) else {
            return Vec::new();
        };
        let Ok(size) = kind.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER) else {
            return Vec::new();
        };
        let mut blob = vec![0u8; size as usize];
        if kind
            .GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut blob, None)
            .is_err()
        {
            return Vec::new();
        }
        blob
    }
}

/// The types of the NAL units in Annex B data, in order.
pub fn nal_types(data: &[u8]) -> Vec<u8> {
    let mut types = Vec::new();
    let mut i = 0;
    while i + 3 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            types.push(data[i + 3] & 0x1F);
            i += 3;
        } else {
            i += 1;
        }
    }
    types
}
