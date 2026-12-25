//! Opening a compression session, in hardware where the Mac can, and setting
//! it up for a window.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_media::kCMVideoCodecType_H264;
use objc2_core_video::{
    kCVImageBufferColorPrimaries_ITU_R_709_2, kCVImageBufferTransferFunction_ITU_R_709_2,
    kCVImageBufferYCbCrMatrix_ITU_R_709_2,
};
use objc2_video_toolbox::{
    kVTCompressionPropertyKey_AllowFrameReordering, kVTCompressionPropertyKey_AverageBitRate,
    kVTCompressionPropertyKey_ColorPrimaries, kVTCompressionPropertyKey_ExpectedFrameRate,
    kVTCompressionPropertyKey_MaxFrameDelayCount, kVTCompressionPropertyKey_MaxKeyFrameInterval,
    kVTCompressionPropertyKey_ProfileLevel, kVTCompressionPropertyKey_RealTime,
    kVTCompressionPropertyKey_TransferFunction,
    kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder,
    kVTCompressionPropertyKey_YCbCrMatrix, kVTProfileLevel_H264_High_AutoLevel,
    kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder,
    kVTVideoEncoderSpecification_EnableLowLatencyRateControl, VTCompressionSession,
    VTSessionCopyProperty, VTSessionSetProperty,
};

use super::Encoder;
use crate::capture::FPS;

impl Encoder {
    /// A compression session for pictures of this size, in hardware when
    /// the Mac has an encoder for it, and whether it does.
    pub(super) fn open(
        width: usize,
        height: usize,
    ) -> Option<(CFRetained<VTCompressionSession>, bool)> {
        Self::open_with(width, height, None, ptr::null_mut())
    }

    pub(super) fn open_with(
        width: usize,
        height: usize,
        callback: objc2_video_toolbox::VTCompressionOutputCallback,
        refcon: *mut c_void,
    ) -> Option<(CFRetained<VTCompressionSession>, bool)> {
        let (width, height) = (i32::try_from(width).ok()?, i32::try_from(height).ok()?);
        let yes = CFBoolean::new(true);
        // Low-latency rate control first, which Apple's hardware encoders
        // have; then any hardware encoder; then whatever encodes at all,
        // which in a machine without a media engine is the software one.
        let specs: [Option<CFRetained<CFDictionary<CFString, CFBoolean>>>; 3] = unsafe {
            [
                Some(CFDictionary::from_slices(
                    &[
                        kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder,
                        kVTVideoEncoderSpecification_EnableLowLatencyRateControl,
                    ],
                    &[yes, yes],
                )),
                Some(CFDictionary::from_slices(
                    &[kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder],
                    &[yes],
                )),
                None,
            ]
        };
        for spec in &specs {
            let mut raw: *mut VTCompressionSession = ptr::null_mut();
            let status = unsafe {
                VTCompressionSession::create(
                    None,
                    width,
                    height,
                    kCMVideoCodecType_H264,
                    spec.as_deref().map(CFDictionary::as_opaque),
                    None,
                    None,
                    callback,
                    refcon,
                    NonNull::from(&mut raw),
                )
            };
            let Some(raw) = NonNull::new(raw) else {
                continue;
            };
            if status != 0 {
                continue;
            }
            let session = unsafe { CFRetained::from_raw(raw) };
            let hardware = unsafe {
                let mut value: *const CFType = ptr::null();
                VTSessionCopyProperty(
                    &session,
                    kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder,
                    None,
                    (&raw mut value).cast(),
                ) == 0
                    && !value.is_null()
                    && {
                        let value = CFRetained::from_raw(NonNull::new_unchecked(value.cast_mut()));
                        value
                            .downcast_ref::<CFBoolean>()
                            .is_some_and(CFBoolean::as_bool)
                    }
            };
            return Some((session, hardware));
        }
        None
    }
}

/// A tenth of a bit per pixel at the frame rate, the rate text stays sharp
/// at, within what a gigabit link carries easily.
fn bit_rate(width: usize, height: usize) -> i32 {
    let pixels = i64::try_from(width * height).unwrap_or(i64::MAX);
    let rate = pixels.saturating_mul(i64::from(FPS)) / 10;
    i32::try_from(rate)
        .unwrap_or(i32::MAX)
        .clamp(2_000_000, 80_000_000)
}

/// Sets a session up for a window's pictures: real time, sharp text.
pub(super) fn configure(session: &VTCompressionSession, width: usize, height: usize) {
    let set = |key: &CFString, value: &CFType| unsafe {
        VTSessionSetProperty(session, key, Some(value));
    };
    unsafe {
        set(kVTCompressionPropertyKey_RealTime, CFBoolean::new(true));
        // No B-frames: each picture shows the moment it is decoded.
        set(
            kVTCompressionPropertyKey_AllowFrameReordering,
            CFBoolean::new(false),
        );
        // Nor any picture held back to look ahead, which the software
        // encoder does otherwise: a window's last change would show
        // only with its next. Not every encoder takes it; `flush`
        // covers those.
        set(
            kVTCompressionPropertyKey_MaxFrameDelayCount,
            &CFNumber::new_i32(0),
        );
        set(
            kVTCompressionPropertyKey_ProfileLevel,
            kVTProfileLevel_H264_High_AutoLevel,
        );
        set(
            kVTCompressionPropertyKey_ExpectedFrameRate,
            &CFNumber::new_i32(FPS),
        );
        // Pictures only come when something changed, so keyframes are
        // asked for when a client needs one rather than on a timer.
        set(
            kVTCompressionPropertyKey_MaxKeyFrameInterval,
            &CFNumber::new_i32(i32::MAX),
        );
        set(
            kVTCompressionPropertyKey_AverageBitRate,
            &CFNumber::new_i32(bit_rate(width, height)),
        );
        // Said in the stream itself so the host's decoder converts the
        // colours the way they were captured.
        set(
            kVTCompressionPropertyKey_ColorPrimaries,
            kCVImageBufferColorPrimaries_ITU_R_709_2,
        );
        set(
            kVTCompressionPropertyKey_TransferFunction,
            kCVImageBufferTransferFunction_ITU_R_709_2,
        );
        set(
            kVTCompressionPropertyKey_YCbCrMatrix,
            kCVImageBufferYCbCrMatrix_ITU_R_709_2,
        );
        session.prepare_to_encode_frames();
    }
}
