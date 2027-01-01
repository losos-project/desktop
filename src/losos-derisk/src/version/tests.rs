use super::Version;

#[test]
fn only_an_older_library_is_refused() {
    let covers = |own: &str, other: &str| Version::parse(own).covers(&Version::parse(other));
    assert!(covers("2.42", "2.42-51"));
    assert!(covers("2.42-50\n", "2.42-51"));
    assert!(covers("2.43", "2.42"));
    assert!(covers("2.100", "2.42"));
    assert!(!covers("2.41-66", "2.42"));
    assert!(!covers("", "2.42"));
    assert!(!covers("2.42", ""));
}
