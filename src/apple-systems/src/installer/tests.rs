use super::*;

#[test]
fn reads_the_helpers_answers() {
    let good = b"HTTP/1.1 200 OK\r\ncontent-length: 27\r\n\r\n{\"result\":{\"upgraded\":true}}";
    assert!(Installer::is_whole(good) && !Installer::is_whole(&good[..50]));
    assert_eq!(Installer::result(good).unwrap()["upgraded"], true);
    let bad = b"HTTP/1.1 400 Bad\r\n\r\n{\"error\":{\"code\":\"x\",\"message\":\"The app is encrypted\"}}";
    assert_eq!(Installer::result(bad).unwrap_err(), "The app is encrypted");
    assert!(Installer::result(b"HTTP/1.1 500 No\r\n\r\n{}").is_err());
}
