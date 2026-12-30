//! What works on any Mac, whether or not a person has allowed anything.
#![cfg(target_os = "macos")]

use macos_calls::accessibility::Element;
use macos_calls::app_kit::Icon;

#[test]
fn an_icon_is_a_png() {
    let icon = Icon::png("/System/Library/CoreServices/Finder.app", 128.0).unwrap();
    assert_eq!(icon[..8], *b"\x89PNG\r\n\x1a\n");
}

#[test]
fn a_process_that_is_no_app_has_nothing() {
    let nobody = Element::application(i32::MAX);
    assert_eq!(nobody.text("AXTitle"), None);
    assert_eq!(nobody.flag("AXFrontmost"), None);
    assert_eq!(nobody.number("AXTitle"), None);
    assert_eq!(nobody.window_number(), None);
    assert!(nobody.element("AXMenuBar").is_none());
    assert_eq!(nobody.elements("AXWindows").len(), 0);
    nobody.set_flag("AXFrontmost", true);
    assert!(nobody.perform("AXPress").is_err());
}
