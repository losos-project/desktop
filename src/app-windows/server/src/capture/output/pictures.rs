//! A window's pictures on their way to its encoder, and its latest again when
//! a keyframe is asked for.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use objc2::runtime::AnyObject;
use objc2::DefinedClass;
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::{CVPixelBufferGetHeight, CVPixelBufferGetWidth};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use objc2_screen_capture_kit::SCStreamFrameInfoStatus;

use super::{Last, WindowOutput};
use crate::capture::encoder::Encoder;
use crate::capture::toll_free;

/// `SCStreamFrameStatus` values that carry a picture.
const FRAME_COMPLETE: i64 = 0;
const FRAME_STARTED: i64 = 4;

/// How long a window must have stayed the same before its last picture is
/// pushed out of the encoder, or made again for a keyframe asked for,
/// rather than the next picture waited for.
const REPEAT_AFTER: Duration = Duration::from_millis(150);

/// How many of a stream's first buffers the log describes: enough to see
/// how a stream starts on a Mac that shows a window late or never.
const SAMPLES_LOGGED: u32 = 3;

impl WindowOutput {
    /// One picture from ScreenCaptureKit, on the window's own queue.
    pub(super) fn picture(&self, sample: &CMSampleBuffer) {
        let ivars = self.ivars();
        let status = frame_status(sample);
        let image = unsafe { sample.image_buffer() };
        if ivars.samples.fetch_add(1, Ordering::Relaxed) < SAMPLES_LOGGED {
            eprintln!(
                "window {}: ScreenCaptureKit sent status {status:?}{}",
                ivars.window,
                if image.is_some() { "" } else { ", no picture" }
            );
        }
        // ScreenCaptureKit also sends a buffer when nothing changed (idle)
        // or the window is hidden. Complete frames carry a picture, and so
        // does the first a stream sends on some Macs, marked started.
        if !matches!(status, Some(FRAME_COMPLETE | FRAME_STARTED)) {
            return;
        }
        let Some(image) = image else {
            return;
        };
        let first = ivars.last.lock().unwrap().replace(Last {
            image: image.clone(),
            at: Instant::now(),
            flushed: false,
        });
        if first.is_none() {
            eprintln!("window {}: first picture", ivars.window);
        }
        self.encode(&image);
    }

    /// The window's first picture from a screenshot instead, unless its
    /// stream sent one meanwhile. `last` stays locked until this one is
    /// encoded, so a newer picture from the stream is encoded after it.
    pub(in crate::capture) fn screenshot(&self, sample: &CMSampleBuffer) {
        let ivars = self.ivars();
        let mut last = ivars.last.lock().unwrap();
        if last.is_some() || ivars.closed.load(Ordering::Relaxed) {
            return;
        }
        let Some(image) = (unsafe { sample.image_buffer() }) else {
            eprintln!("window {}: a screenshot, no picture", ivars.window);
            return;
        };
        eprintln!("window {}: first picture, a screenshot", ivars.window);
        self.encode(&image);
        *last = Some(Last {
            image,
            at: Instant::now(),
            flushed: false,
        });
    }

    /// Called each tick, off the window's queue. Once a window has stayed
    /// the same a moment, its latest picture is pushed out of the encoder,
    /// which may hold a picture back until the next one comes, and that
    /// for a still window is never. It is made again as a keyframe if one
    /// was asked for meanwhile: by a connection that has just started
    /// watching, or a decoder that lost its place.
    pub(in crate::capture) fn still(&self) {
        let ivars = self.ivars();
        let last = ivars.last.lock().unwrap().clone();
        let Some(last) = last else { return };
        // A window that is changing sends its own pictures in a moment.
        if last.at.elapsed() < REPEAT_AFTER {
            return;
        }
        let repeat = ivars.keyframe.load(Ordering::Relaxed);
        if !repeat && last.flushed {
            return;
        }
        if repeat {
            self.encode(&last.image);
        }
        if let Some(encoder) = ivars.encoder.lock().unwrap().as_ref() {
            encoder.flush();
        }
        let mut now = ivars.last.lock().unwrap();
        // Unless a new picture came meanwhile, which is the encoder's again.
        if let Some(now) = now.as_mut().filter(|n| n.at == last.at) {
            now.flushed = true;
            if repeat {
                now.at = Instant::now();
            }
        }
    }

    fn encode(&self, image: &objc2_core_video::CVImageBuffer) {
        let ivars = self.ivars();
        let width = CVPixelBufferGetWidth(image);
        let height = CVPixelBufferGetHeight(image);
        let mut encoder = ivars.encoder.lock().unwrap();
        if encoder
            .as_ref()
            .is_none_or(|e| e.width != width || e.height != height)
        {
            *encoder = Encoder::new(
                width,
                height,
                ivars.window,
                ivars.hub.clone(),
                ivars.keyframe.clone(),
            );
            ivars.keyframe.store(true, Ordering::Relaxed);
        }
        let Some(encoder) = encoder.as_ref() else {
            return;
        };
        let keyframe = ivars.keyframe.swap(false, Ordering::Relaxed);
        let micros = i64::try_from(ivars.epoch.elapsed().as_micros()).unwrap_or(i64::MAX);
        encoder.encode(image, micros, keyframe);
    }
}

/// `SCStreamFrameInfoStatus` of a sample: 0 complete, 1 idle, 2 blank, ...
fn frame_status(sample: &CMSampleBuffer) -> Option<i64> {
    let attachments = unsafe { sample.sample_attachments_array(false) }?;
    let attachments: &NSArray<NSDictionary<NSString, AnyObject>> = toll_free(&*attachments);
    let first = attachments.firstObject()?;
    let status = first.objectForKey(unsafe { SCStreamFrameInfoStatus })?;
    Some(status.downcast_ref::<NSNumber>()?.integerValue() as i64)
}
