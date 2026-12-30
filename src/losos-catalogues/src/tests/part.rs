use crate::part::Part;

#[test]
fn a_thing_is_what_its_main_noun_says() {
    let parts = [
        "Printer driver 5.1 for Windows",
        "Microsoft .NET Runtime 9.0 (x64)",
        "Eclipse Temurin JDK with Hotspot 21",
        "Plug-in for Photoshop",
        "Windows Software Development Kit",
        "Fennel - runtime libraries",
    ];
    for part in parts {
        assert!(Part::of(part).is_part(), "{part}");
    }
    assert!(Part::of("Command-line tool").is_for_terminals());
    let apps = [
        "Driver Updater",
        "Font Manager",
        "Editor with plugins",
        "Browser, extensions included",
        "Standalone runtime",
        "Codec",
        // As likely one of photos or music.
        "Photo library",
    ];
    for app in apps {
        assert!(!Part::of(app).is_part(), "{app}");
    }
}

#[test]
fn on_android_a_tool_is_an_app() {
    let is_addition = |text: &str| Part::of(text).is_addition();
    assert!(is_addition("OsmAnd contour lines plugin"));
    assert!(is_addition("Dark icon pack"));
    assert!(!is_addition("Python interpreter"));
    assert!(!is_addition("Keyboard for Vim users"));
}
