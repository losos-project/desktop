//! H.264 from Windows' own Media Foundation encoder, the software one every
//! Windows 10 and 11 has: `mfh264enc.dll`, licensed with Windows, so nothing
//! of an encoder ships with this program. It runs in low-latency mode with
//! no reordering, so each picture put in comes out as soon as it is coded,
//! in Annex B, which is what the protocol carries.

use std::mem::ManuallyDrop;

use windows::core::{Interface, GUID};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;

/// Frames a second the encoder is told to expect, which sets its bit budget.
pub const FPS: u32 = 30;

pub struct Encoder {
    transform: IMFTransform,
    codec: ICodecAPI,
    pub width: u32,
    pub height: u32,
    /// The parameter sets (SPS and PPS) in Annex B, put before a keyframe
    /// that the encoder did not put them in front of.
    header: Vec<u8>,
    frames: i64,
    /// What the encoder has said about how large an output sample is.
    output_size: u32,
}

/// An encoded picture.
pub struct Picture {
    pub data: Vec<u8>,
    pub keyframe: bool,
}

fn pack(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

/// Starts Media Foundation for this process. Once is enough.
pub fn startup() -> windows::core::Result<()> {
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }
}

impl Encoder {
    pub fn new(width: u32, height: u32) -> windows::core::Result<Self> {
        unsafe {
            let transform: IMFTransform =
                CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER)?;
            // The bit rate of a screen: a window of text and a window of
            // video both come out well at about 0.2 bits a pixel at 30 fps.
            let bitrate = (u64::from(width) * u64::from(height) * 6).clamp(400_000, 20_000_000);

            let output = MFCreateMediaType()?;
            output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            output.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
            output.SetUINT32(&MF_MT_AVG_BITRATE, bitrate as u32)?;
            output.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))?;
            output.SetUINT64(&MF_MT_FRAME_RATE, pack(FPS, 1))?;
            output.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
            output.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            output.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            output.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
            output.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
            output.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
            output.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
            transform.SetOutputType(0, &output, 0)?;

            let input = MFCreateMediaType()?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            input.SetUINT64(&MF_MT_FRAME_SIZE, pack(width, height))?;
            input.SetUINT64(&MF_MT_FRAME_RATE, pack(FPS, 1))?;
            input.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
            input.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            input.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
            input.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
            input.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
            input.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
            transform.SetInputType(0, &input, 0)?;

            let codec: ICodecAPI = transform.cast()?;
            // Settings the encoder may not take are not worth failing for:
            // it is still an encoder without them, only a slower one.
            let set = |api: &GUID, value: VARIANT| {
                let _ = codec.SetValue(api, &value);
            };
            set(&CODECAPI_AVLowLatencyMode, VARIANT::from(true));
            set(&CODECAPI_AVEncMPVDefaultBPictureCount, VARIANT::from(0u32));
            // Keyframes are asked for, when a client starts watching or
            // loses its place, and otherwise rare.
            set(&CODECAPI_AVEncMPVGOPSize, VARIANT::from(FPS * 30));
            set(
                &CODECAPI_AVEncCommonRateControlMode,
                VARIANT::from(eAVEncCommonRateControlMode_UnconstrainedVBR.0 as u32),
            );
            set(
                &CODECAPI_AVEncCommonMeanBitRate,
                VARIANT::from(bitrate as u32),
            );

            let info = transform.GetOutputStreamInfo(0)?;
            let header = sequence_header(&transform);

            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Encoder {
                transform,
                codec,
                width,
                height,
                header,
                frames: 0,
                output_size: info.cbSize.max(1 << 16),
            })
        }
    }

    /// Whether the encoder runs in hardware. This one is always software.
    pub fn kind() -> &'static str {
        "software"
    }

    /// Makes the next picture a keyframe.
    pub fn force_keyframe(&self) {
        unsafe {
            let _ = self
                .codec
                .SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1u32));
        }
    }

    /// Encodes one NV12 picture of this encoder's size, `micros` into the
    /// stream, and returns what came out: usually the one picture.
    pub fn encode(&mut self, nv12: &[u8], micros: u64) -> windows::core::Result<Vec<Picture>> {
        unsafe {
            let buffer = MFCreateMemoryBuffer(nv12.len() as u32)?;
            let mut at = std::ptr::null_mut();
            buffer.Lock(&mut at, None, None)?;
            std::ptr::copy_nonoverlapping(nv12.as_ptr(), at, nv12.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(nv12.len() as u32)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            // Media Foundation counts in hundred nanoseconds.
            sample.SetSampleTime(micros as i64 * 10)?;
            sample.SetSampleDuration(10_000_000 / i64::from(FPS))?;
            self.transform.ProcessInput(0, &sample, 0)?;
            self.frames += 1;
            self.drain()
        }
    }

    fn drain(&mut self) -> windows::core::Result<Vec<Picture>> {
        let mut out = Vec::new();
        loop {
            unsafe {
                let buffer = MFCreateMemoryBuffer(self.output_size)?;
                let sample = MFCreateSample()?;
                sample.AddBuffer(&buffer)?;
                let mut slot = [MFT_OUTPUT_DATA_BUFFER {
                    dwStreamID: 0,
                    pSample: ManuallyDrop::new(Some(sample)),
                    dwStatus: 0,
                    pEvents: ManuallyDrop::new(None),
                }];
                let mut status = 0;
                let result = self.transform.ProcessOutput(0, &mut slot, &mut status);
                let [slot] = slot;
                let sample = ManuallyDrop::into_inner(slot.pSample);
                drop(ManuallyDrop::into_inner(slot.pEvents));
                match result {
                    Ok(()) => {
                        let Some(sample) = sample else { continue };
                        let buffer = sample.ConvertToContiguousBuffer()?;
                        let mut at = std::ptr::null_mut();
                        let mut len = 0;
                        buffer.Lock(&mut at, None, Some(&mut len))?;
                        let data = std::slice::from_raw_parts(at, len as usize).to_vec();
                        buffer.Unlock()?;
                        out.push(self.picture(data));
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                    Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                        // The encoder settled on an output type of its own,
                        // with the parameter sets in it.
                        self.header = sequence_header(&self.transform);
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(out)
    }

    fn picture(&self, mut data: Vec<u8>) -> Picture {
        let types = nal_types(&data);
        let keyframe = types.contains(&5);
        if keyframe && !types.contains(&7) && !self.header.is_empty() {
            let mut with = self.header.clone();
            with.extend_from_slice(&data);
            data = with;
        }
        Picture { data, keyframe }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            let _ = self
                .transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
        }
    }
}

/// The SPS and PPS in the output type, as Annex B. Empty when the encoder
/// has not published them.
fn sequence_header(transform: &IMFTransform) -> Vec<u8> {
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
