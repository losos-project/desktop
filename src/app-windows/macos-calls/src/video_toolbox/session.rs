//! Opening a compression session, in hardware where the Mac can, and setting
//! it up.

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
    kVTVideoEncoderSpecification_EnableLowLatencyRateControl, VTCompressionOutputCallback,
    VTCompressionSession, VTSessionCopyProperty, VTSessionSetProperty,
};

use super::Settings;

/// A compression session, and the encoder and rate control it asks for.
pub(super) struct Session;

impl Session {
    /// A session for such pictures, and whether it encodes in hardware.
    ///
    /// # Safety
    /// `callback` may be called with `refcon` on any thread until the session
    /// is over.
    pub(super) unsafe fn open(
        width: usize,
        height: usize,
        callback: VTCompressionOutputCallback,
        refcon: *mut c_void,
    ) -> Option<(CFRetained<VTCompressionSession>, bool)> {
        let (width, height) = (i32::try_from(width).ok()?, i32::try_from(height).ok()?);
        Self::specifications().iter().find_map(|specification| {
            let mut session: *mut VTCompressionSession = ptr::null_mut();
            // SAFETY: the session is written during the call, if at all, and
            // the callback is the caller's promise.
            let status = unsafe {
                VTCompressionSession::create(
                    None,
                    width,
                    height,
                    kCMVideoCodecType_H264,
                    specification.as_deref().map(CFDictionary::as_opaque),
                    None,
                    None,
                    callback,
                    refcon,
                    NonNull::from(&mut session),
                )
            };
            let session = NonNull::new(session).filter(|_| status == 0)?;
            // SAFETY: what is created is the caller's to release.
            let session = unsafe { CFRetained::from_raw(session) };
            let hardware = Self::in_hardware(&session);
            Some((session, hardware))
        })
    }

    /// Low-latency rate control first, which Apple's hardware encoders have;
    /// then any hardware encoder; then whatever encodes at all, which in a
    /// machine without a media engine is the software one.
    fn specifications() -> [Option<CFRetained<CFDictionary<CFString, CFBoolean>>>; 3] {
        // SAFETY: names the framework sets before anything can run.
        let (hardware, low_latency) = unsafe {
            (
                kVTVideoEncoderSpecification_EnableHardwareAcceleratedVideoEncoder,
                kVTVideoEncoderSpecification_EnableLowLatencyRateControl,
            )
        };
        let yes = CFBoolean::new(true);
        [
            Some(CFDictionary::from_slices(
                &[hardware, low_latency],
                &[yes, yes],
            )),
            Some(CFDictionary::from_slices(&[hardware], &[yes])),
            None,
        ]
    }

    fn in_hardware(session: &VTCompressionSession) -> bool {
        let mut value: *const CFType = ptr::null();
        // SAFETY: the value is written during the call, if at all.
        let status = unsafe {
            VTSessionCopyProperty(
                session,
                kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder,
                None,
                (&raw mut value).cast(),
            )
        };
        let Some(value) = NonNull::new(value.cast_mut()).filter(|_| status == 0) else {
            return false;
        };
        // SAFETY: what is copied is the caller's to release.
        unsafe { CFRetained::from_raw(value) }
            .downcast_ref::<CFBoolean>()
            .is_some_and(CFBoolean::as_bool)
    }

    /// Sets a session up for pictures of a screen: real time, sharp text.
    pub(super) fn configure(session: &VTCompressionSession, settings: &Settings) {
        let number = CFNumber::new_i32;
        let (none, any) = (number(0), number(i32::MAX));
        let (rate, bits) = (
            number(settings.pictures_per_second()),
            number(settings.bit_rate()),
        );
        // SAFETY: names the frameworks set before anything can run.
        let properties: [(&CFString, &CFType); 10] = unsafe {
            [
                (kVTCompressionPropertyKey_RealTime, CFBoolean::new(true)),
                // No B-frames: each picture shows the moment it is decoded.
                (
                    kVTCompressionPropertyKey_AllowFrameReordering,
                    CFBoolean::new(false),
                ),
                // Nor any picture held back to look ahead, which the software
                // encoder does otherwise: a window's last change would show
                // only with its next. Not every encoder takes it; `flush`
                // covers those.
                (kVTCompressionPropertyKey_MaxFrameDelayCount, &none),
                (
                    kVTCompressionPropertyKey_ProfileLevel,
                    kVTProfileLevel_H264_High_AutoLevel,
                ),
                (kVTCompressionPropertyKey_ExpectedFrameRate, &rate),
                // Pictures only come when something changed, so keyframes are
                // asked for when a client needs one rather than on a timer.
                (kVTCompressionPropertyKey_MaxKeyFrameInterval, &any),
                (kVTCompressionPropertyKey_AverageBitRate, &bits),
                // Said in the stream itself so the host's decoder converts
                // the colours the way they were captured.
                (
                    kVTCompressionPropertyKey_ColorPrimaries,
                    kCVImageBufferColorPrimaries_ITU_R_709_2,
                ),
                (
                    kVTCompressionPropertyKey_TransferFunction,
                    kCVImageBufferTransferFunction_ITU_R_709_2,
                ),
                (
                    kVTCompressionPropertyKey_YCbCrMatrix,
                    kCVImageBufferYCbCrMatrix_ITU_R_709_2,
                ),
            ]
        };
        for (key, value) in properties {
            // SAFETY: each value has the type its property is documented to
            // have. An encoder that does not know one goes without it.
            unsafe { VTSessionSetProperty(session, key, Some(value)) };
        }
        // SAFETY: the session is open.
        unsafe { session.prepare_to_encode_frames() };
    }
}
