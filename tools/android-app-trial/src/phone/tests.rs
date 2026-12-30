use super::*;

#[test]
fn a_download_that_failed_says_nothing_of_the_app() {
    let refused = Install::failed("Android did not take it: no such ABI");
    assert_eq!(refused, Install::Refused("no such ABI".to_owned()));
    let offline = Install::failed("f-droid.org could not be reached: timeout");
    assert!(matches!(offline, Install::NotGot(_)));
}

#[test]
fn androids_own_windows_about_an_app_are_told_from_the_apps() {
    let windows = "Window #0 Window{1a u0 Application Error: org.a}:\n  mAttrs={(0,0)}\n\
                   Window #1 Window{2b u0 org.b/org.b.Main}:\n    fl=LAYOUT_IN_SCREEN SECURE\n\
                   Window #2 Window{3c u0 org.c/org.c.InsecureView}:\n    fl=LAYOUT_IN_SCREEN\n";
    assert!(Phone::tells_a_stop(windows, "org.a"));
    assert!(!Phone::tells_a_stop(windows, "org.b"));
    assert!(Phone::is_secure(windows, "org.b"));
    assert!(!Phone::is_secure(windows, "org.c"));
}
