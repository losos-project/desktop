//! H.264 from Windows' own Media Foundation encoder, the software one every
//! Windows 10 and 11 has: `mfh264enc.dll`, licensed with Windows, so nothing
//! of an encoder ships with this program. It runs in low-latency mode with
//! no reordering, so each picture put in comes out as soon as it is coded,
//! in Annex B, which is what the protocol carries.

mod nal;
mod setup;

use std::mem::ManuallyDrop;

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Variant::VARIANT;

pub use nal::nal_types;
use nal::sequence_header;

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
            sample.SetSampleDuration(10_000_000 / i64::from(Self::fps()))?;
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
