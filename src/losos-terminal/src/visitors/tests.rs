use super::*;

#[test]
fn nobody_comes_in_once_it_is_closed() {
    let way = Way::new(42, 7);
    let visitors = Visitors::default();
    let (mut window, theirs) = UnixStream::pair().unwrap();
    let inside = visitors.clone();
    let there = thread::spawn(move || inside.welcome(theirs, way));
    let mut told = [0; 5];
    window.read_exact(&mut told).unwrap();
    assert_eq!(&told, b"42 7\n");
    assert!(!visitors.close());
    drop(window);
    there.join().unwrap();
    assert!(visitors.close());

    let (mut late, theirs) = UnixStream::pair().unwrap();
    visitors.welcome(theirs, way);
    assert_eq!(late.read(&mut told).unwrap(), 0);
}
