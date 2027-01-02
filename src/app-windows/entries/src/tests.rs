//! Entries written for a guest's apps, and their quoting.

use super::*;

fn app(id: &str, name: &str) -> AppInfo {
    AppInfo {
        id: id.into(),
        name: name.into(),
        icon: Some(base64::engine::general_purpose::STANDARD.encode(b"png")),
        opens: Vec::new(),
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

#[test]
fn an_app_that_opens_files_goes_through_router() {
    let mut types = Types::default();
    types.add("60:application/msword:*.doc\n50:text/x-other:*.doc\n50:text/rtf:*.rtf\n");
    let mut word = app("Word", "Word");
    word.opens = [".DOC", ".rtf", ".xyz", "text/plain", "text/rtf", "a\nb/c;"]
        .map(str::to_owned)
        .to_vec();
    let own = ["windows-app-support".to_owned()];
    let text = entry("windows", "Windows", &own, &word, &types);
    assert!(text.contains("Exec=losos-router in windows Word %f\n"));
    assert!(text.ends_with("MimeType=application/msword;text/rtf;text/plain;\n"));
    let pure = ["puredarwin".to_owned()];
    let text = entry("puredarwin", "PureDarwin", &pure, &word, &types);
    assert!(text.contains("Exec=losos-router in puredarwin Word %f\n"));
    word.opens.clear();
    let text = entry("windows", "Windows", &own, &word, &types);
    assert!(text.contains("Exec=windows-app-support open Word\n"));
}

#[test]
fn an_app_of_a_guest_router_does_not_know_keeps_its_own_command() {
    let mut chess = app("com.apple.Chess", "Chess");
    chess.opens = vec!["text/plain".to_owned()];
    let elsewhere = ["app-windows", "--server", "10.0.2.2:7180"].map(str::to_owned);
    let text = entry("macos", "macOS", &elsewhere, &chess, &Types::default());
    assert!(text.contains("Exec=app-windows --server 10.0.2.2:7180 open com.apple.Chess\n"));
    assert!(text.ends_with("MimeType=\n"));
}
