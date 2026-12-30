use super::*;

#[test]
fn every_length_is_aligned_zeroed_and_whole() {
    for len in [1, 512, ALIGN, ALIGN + 1, 4 << 20] {
        let mut buf = AlignedBuf::new(len);
        assert_eq!(buf.len(), len);
        assert!(buf.as_ptr().addr().is_multiple_of(ALIGN));
        assert!(buf.iter().all(|&byte| byte == 0));
        buf.fill(1);
        assert!(buf.iter().all(|&byte| byte == 1));
    }
}
