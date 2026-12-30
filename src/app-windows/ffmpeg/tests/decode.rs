//! A keyframe through the FFmpeg this is linked with, in software.

use app_windows_ffmpeg::H264;
use base64::Engine as _;

/// A keyframe of 64x64 black pixels.
fn keyframe() -> Vec<u8> {
    base64::prelude::BASE64_STANDARD
        .decode("AAAAAWdCwAraEJsBEAAAAwAQAAADAyjxImoAAAABaM4PyAAAAWWIhDomKAAJAsnJyddddddddddddeA=")
        .unwrap()
}

#[test]
fn a_keyframe_becomes_black_pixels() {
    let mut decoder = H264::open(false).unwrap();
    assert!(!decoder.on_gpu());
    for _ in 0..2 {
        decoder.send(&keyframe()).unwrap();
        let picture = decoder.receive().unwrap().unwrap();
        assert_eq!((picture.width(), picture.height()), (64, 64));
        assert_eq!((picture.stride(), picture.buffer_len()), (256, 256 * 65));
        let mut pixels = vec![0xff; picture.buffer_len()];
        picture.write_bgrx(&mut pixels).unwrap();
        for pixel in pixels[..256 * 64].as_chunks::<4>().0 {
            // FFmpeg's versions round a little differently.
            assert!(pixel[..3].iter().all(|byte| *byte < 3), "{pixel:?}");
        }
        assert!(decoder.receive().unwrap().is_none());
    }
}

#[test]
fn a_buffer_that_is_too_short_is_refused() {
    let mut decoder = H264::open(false).unwrap();
    decoder.send(&keyframe()).unwrap();
    let picture = decoder.receive().unwrap().unwrap();
    // The picture alone, without the spare row.
    let mut pixels = vec![7; 256 * 64];
    let refused = picture.write_bgrx(&mut pixels).unwrap_err();
    assert_eq!(
        refused,
        "a buffer of 16384 bytes, but the picture needs 16640"
    );
    assert!(pixels.iter().all(|byte| *byte == 7));
}

#[test]
fn what_is_no_video_is_an_error_and_a_keyframe_works_after_it() {
    let mut decoder = H264::open(false).unwrap();
    assert!(decoder.receive().unwrap().is_none());
    for broken in [&b""[..], b"\0\0\0\x01\x65nothing"] {
        let refused = decoder.send(broken).unwrap_err();
        assert!(refused.starts_with("decoding: "), "{refused}");
    }
    decoder.send(&keyframe()).unwrap();
    assert!(decoder.receive().unwrap().is_some());
}

#[test]
fn says_what_it_keeps_once_the_stream_has_a_size() {
    let mut decoder = H264::open(false).unwrap();
    let kept = decoder.kept();
    assert_eq!(
        (kept.width(), kept.height(), kept.picture_bytes()),
        (0, 0, 0)
    );
    decoder.send(&keyframe()).unwrap();
    drop(decoder.receive().unwrap());
    let kept = decoder.kept();
    // A byte of brightness for each pixel, and half a byte of colour.
    assert_eq!((kept.width(), kept.height()), (64, 64));
    assert!(kept.picture_bytes() >= 64 * 64 * 3 / 2, "{kept:?}");
    assert!(kept.pictures() >= 1, "{kept:?}");
}

#[test]
fn a_decoder_moves_to_another_thread() {
    let mut decoder = H264::open(false).unwrap();
    decoder.send(&keyframe()).unwrap();
    std::thread::spawn(move || assert!(decoder.receive().unwrap().is_some()))
        .join()
        .unwrap();
}
