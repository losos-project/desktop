use super::*;

#[test]
fn the_language_stays_the_persons() {
    assert_eq!(GuestFiles::language("sk_SK.UTF-8"), "sk");
    assert_eq!(GuestFiles::language("C.UTF-8"), "en");
    assert_eq!(GuestFiles::language(""), "en");
}
