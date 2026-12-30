use std::ptr::{self, NonNull};
use std::sync::{mpsc, Arc, Mutex};

use objc2_core_foundation::CFRetained;
use objc2_core_video::{
    kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, CVPixelBuffer, CVPixelBufferCreate,
};

use super::*;
use crate::Picture;

fn picture(width: usize, height: usize) -> Picture {
    let mut buffer: *mut CVPixelBuffer = ptr::null_mut();
    // SAFETY: the buffer is written during the call, if at all.
    let status = unsafe {
        CVPixelBufferCreate(
            None,
            width,
            height,
            kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
            None,
            NonNull::from(&mut buffer),
        )
    };
    assert_eq!(status, 0);
    // SAFETY: what is created is the caller's to release.
    Picture::new(unsafe { CFRetained::from_raw(NonNull::new(buffer).unwrap()) })
}

fn settings() -> Settings {
    Settings::new(640, 480, 60, 2_000_000)
}

#[test]
fn a_picture_comes_out_as_a_keyframe() {
    let (sent, received) = mpsc::channel();
    let sent = Mutex::new(sent);
    let encoder = Encoder::new(&settings(), move |encoded| {
        sent.lock().unwrap().send(encoded).unwrap();
    })
    .unwrap();
    let picture = picture(640, 480);
    assert_eq!((picture.width(), picture.height()), (640, 480));
    encoder.encode(&picture, 7, true).unwrap();
    encoder.flush().unwrap();
    let first = received.recv().unwrap().unwrap();
    assert!(first.is_keyframe());
    assert_eq!(first.micros(), 7);
    // The sequence and the picture parameter set.
    let kinds: Vec<u8> = first.parameter_sets().iter().map(|s| s[0] & 31).collect();
    assert_eq!(kinds, [7, 8]);
    assert!(first.units().len() > 4);
}

#[test]
fn an_encoder_that_is_over_lets_go_of_its_receiver() {
    let held = Arc::new(());
    let receiver = held.clone();
    let encoder = Encoder::new(&settings(), move |_| {
        let _ = &receiver;
    })
    .unwrap();
    encoder.encode(&picture(640, 480), 0, true).unwrap();
    encoder.flush().unwrap();
    drop(encoder);
    assert_eq!(Arc::strong_count(&held), 1);
    // A size no encoder has.
    let receiver = held.clone();
    let none = Settings::new(usize::MAX, 480, 60, 2_000_000);
    assert!(Encoder::new(&none, move |_| drop(receiver.clone())).is_none());
    assert_eq!(Arc::strong_count(&held), 1);
}
