//! Entries written for a guest's apps, and their quoting.

use super::*;

fn app(id: &str, name: &str) -> AppInfo {
    AppInfo {
        id: id.into(),
        name: name.into(),
        icon: Some(base64::engine::general_purpose::STANDARD.encode(b"png")),
    }
}

#[test]
fn entries_match_windows_and_come_and_go() {
    let root = std::env::temp_dir().join(format!("app-windows-entries-{}", std::process::id()));
    let places = Places {
        applications: root.join("applications"),
        icons: root.join("icons"),
    };
    std::fs::create_dir_all(&places.applications).unwrap();
    std::fs::write(places.applications.join("org.other.desktop"), "keep").unwrap();
    let exec = vec!["macos-app-support".to_owned()];
    let apps = [
        app("com.apple.TextEdit", "TextEdit"),
        app("bad/../id", "Nope"),
    ];
    assert_eq!(sync(&places, "macos", "macOS", &exec, &apps).unwrap(), 1);
    let text =
        std::fs::read_to_string(places.applications.join("macos.com.apple.TextEdit.desktop"))
            .unwrap();
    assert!(text.contains("Exec=macos-app-support open com.apple.TextEdit\n"));
    assert!(text.contains("StartupWMClass=macos.com.apple.TextEdit\n"));
    assert_eq!(
        std::fs::read(places.icons.join("macos.com.apple.TextEdit.png")).unwrap(),
        b"png"
    );
    sync(&places, "macos", "macOS", &exec, &[]).unwrap();
    assert!(!places
        .applications
        .join("macos.com.apple.TextEdit.desktop")
        .exists());
    assert!(places.applications.join("org.other.desktop").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn quoting() {
    assert_eq!(quote("plain"), "plain");
    assert_eq!(quote("two words"), "\"two words\"");
    assert_eq!(quote("100%$"), "\"100%%\\$\"");
}
