use super::*;

#[test]
fn nothing_is_read_or_written_past_the_end() {
    let size = size_of::<PARTITION_INFORMATION_EX>();
    let mut buffer = Buffer::zeroed(size + 8);
    let entry = PARTITION_INFORMATION_EX {
        StartingOffset: 7,
        ..PARTITION_INFORMATION_EX::default()
    };
    assert!(buffer.write(8, entry).is_some());
    let read: PARTITION_INFORMATION_EX = buffer.read(8).unwrap();
    assert_eq!(read.StartingOffset, 7);
    for at in [9, usize::MAX] {
        assert!(buffer.write(at, entry).is_none());
        assert!(buffer.read::<PARTITION_INFORMATION_EX>(at).is_none());
    }
}
