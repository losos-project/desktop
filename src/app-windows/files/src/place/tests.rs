use super::Place;

#[cfg(not(windows))]
#[test]
fn nothing_is_above_the_top() {
    let place = Place::of(b"/etc/../../../usr//./bin/").expect("a place");
    assert_eq!(place.text(), b"/usr/bin");
    assert_eq!(Place::of(b"/..").expect("the top").text(), b"/");
}

#[cfg(windows)]
#[test]
fn the_drives_are_under_the_top() {
    let place = Place::of(b"/C:/Users/../Windows").expect("a place");
    assert_eq!(place.text(), b"/C:/Windows");
    assert!(Place::of(b"/C:/..").expect("the top").is_top());
    assert!(Place::of(b"/C:/a.txt:hidden").is_err());
    assert!(Place::of(b"/etc").is_err());
}
