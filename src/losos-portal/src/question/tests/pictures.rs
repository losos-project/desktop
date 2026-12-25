//! Screenshots and wallpapers: what a machine may ask for, and what it gets.

use super::*;

fn sent(name: &str) -> Value<'static> {
    let path = Picture::uploads(Path::new("/home/alice"), "work").join(name);
    Value::from(crate::uri_from_path(&path))
}

#[test]
fn a_machines_screenshot_is_always_framed_by_the_person() {
    let given = options(&[("permission_store_checked", Value::from(true))]);
    let shot = |machine| {
        let fields = vec![given.try_clone().unwrap()];
        ask(SCREENSHOT, "Screenshot", machine, fields).unwrap()
    };
    let machine = shot(Some("work"));
    assert_eq!(machine[3], options(&[("interactive", Value::from(true))]));
    assert_eq!(machine[1], Value::from("work: org.example.App"));
    let host = shot(None);
    assert_eq!(host[3], given);
    assert_eq!(host[1], Value::from("org.example.App"));
    // A machine may be called anything, and is a machine all the same.
    let named = shot(Some("host"));
    assert_eq!(named[3], machine[3]);
}

#[test]
fn a_machine_says_what_the_screenshot_is_of() {
    let kept = |target: Value<'static>| {
        let fields = vec![options(&[("target", target)])];
        let asked = ask(SCREENSHOT, "Screenshot", Some("work"), fields).unwrap();
        let options = Question::options(&asked, 3).unwrap();
        assert_eq!(options["interactive"], Value::from(true));
        options.contains_key("target")
    };
    assert!(kept(Value::from(1_u32)));
    assert!(kept(Value::from(4_u32)));
    // A window, two at once, and no target at all.
    assert!(!kept(Value::from(2_u32)));
    assert!(!kept(Value::from(5_u32)));
    assert!(!kept(Value::from("screen")));
}

#[test]
fn a_machine_sets_only_a_picture_it_sent_and_only_when_asked() {
    let set = |machine, uri| {
        let given = options(&[("set-on", Value::from("both"))]);
        ask(WALLPAPER, "SetWallpaperURI", machine, vec![uri, given])
    };
    let fields = set(Some("work"), sent("sky.png")).unwrap();
    let shown = [
        ("set-on", Value::from("both")),
        ("show-preview", Value::from(true)),
    ];
    assert_eq!(fields[4], options(&shown));
    assert_eq!(fields[1], Value::from("work: org.example.App"));
    assert!(set(Some("other"), sent("sky.png")).is_err());
    let private = || Value::from("file:///home/alice/Pictures/private.png");
    assert!(set(Some("work"), private()).is_err());
    let host = set(None, private()).unwrap();
    assert_eq!(host[4], options(&shown[..1]));
}
