use super::*;

#[test]
fn a_frame_too_large_to_count_has_no_format() {
    assert_eq!(Format::yuyv(1280, 720).unwrap().sizeimage, 1_843_200);
    assert!(Format::yuyv(u32::MAX, 1).is_none());
    assert!(Format::yuyv(1 << 20, 1 << 12).is_none());
}
