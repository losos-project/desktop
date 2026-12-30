use super::Heap;

#[test]
fn room_is_used_again() {
    let mut heap = Heap::new();
    assert!(heap.take(1).is_none());
    heap.add(1, (), Heap::<()>::section_for(1));
    let first = heap.take(4096).unwrap().0;
    let second = heap.take(65537).unwrap().0;
    let third = heap.take(4096).unwrap().0;
    assert_eq!(
        (first.offset(), second.offset(), third.offset()),
        (0, 1 << 16, 3 << 16)
    );
    assert_eq!(heap.put_back(second), None);
    assert_eq!(heap.take(1 << 16).unwrap().0.offset(), 1 << 16);
    assert!(heap.take(4 << 20).is_none());
    assert!(heap.take(u64::MAX).is_none());
}

#[test]
fn a_large_section_goes_when_it_is_empty() {
    let mut heap = Heap::new();
    heap.add(1, (), Heap::<()>::section_for(1));
    let small = heap.take(1).unwrap().0;
    heap.add(2, (), Heap::<()>::section_for(64 << 20));
    let large = heap.take(64 << 20).unwrap().0;
    assert_eq!(heap.put_back(large), Some(2));
    assert_eq!(heap.put_back(small), None);
    assert_eq!(heap.numbers().collect::<Vec<_>>(), [1]);
}
