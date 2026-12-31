use super::*;

#[test]
fn a_download_that_failed_says_nothing_of_the_app() {
    let refused = Install::failed("Android did not take it: no such ABI");
    assert_eq!(refused, Install::Refused("no such ABI".to_owned()));
    let offline = Install::failed("f-droid.org could not be reached: timeout");
    assert!(matches!(offline, Install::NotGot(_)));
}
