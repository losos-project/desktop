use app_windows_protocol::AppInfo;

use super::Entry;

struct Menu;

impl Menu {
    fn of(names: &[&str]) -> Vec<AppInfo> {
        let app = |name: &&str| AppInfo {
            id: name.replace(' ', "_"),
            name: (*name).to_owned(),
            icon: None,
            opens: Vec::new(),
        };
        names.iter().map(app).collect()
    }
}

#[test]
fn the_app_itself_is_opened() {
    let before = Menu::of(&["Notepad", "Microsoft Edge"]);
    let brought = |package: &str, names: &[&str]| {
        let mut after = before.clone();
        after.extend(Menu::of(names));
        Entry::brought(package, &before, &after).map(|entry| entry.name)
    };
    let vlc = [
        "Documentation",
        "VideoLAN Website",
        "VLC media player - reset preferences and cache files",
        "VLC media player skinned",
        "VLC media player",
    ];
    assert_eq!(
        brought("VideoLAN.VLC", &vlc).as_deref(),
        Some("VLC media player")
    );
    let office = ["LibreOffice Math", "LibreOffice", "LibreOffice Writer"];
    let office = brought("TheDocumentFoundation.LibreOffice", &office);
    assert_eq!(office.as_deref(), Some("LibreOffice"));
    let zip = brought("7zip.7zip", &["7-Zip Help", "7-Zip File Manager"]);
    assert_eq!(zip.as_deref(), Some("7-Zip File Manager"));
    // Its name has nothing of the package's.
    let other = brought("dotPDN.PaintDotNet", &["paint.net"]);
    assert_eq!(other.as_deref(), Some("paint.net"));
}

#[test]
fn an_app_that_was_there_has_to_match() {
    let apps = Menu::of(&[
        "Microsoft Edge",
        "Visual Studio Code",
        "Google Chrome",
        "7-Zip Help",
        "7-Zip File Manager",
    ]);
    let there = |package: &str| Entry::brought(package, &apps, &apps).map(|entry| entry.name);
    let code = there("Microsoft.VisualStudioCode");
    assert_eq!(code.as_deref(), Some("Visual Studio Code"));
    assert_eq!(there("google-chrome").as_deref(), Some("Google Chrome"));
    let zip = there("7zip.7zip");
    assert_eq!(zip.as_deref(), Some("7-Zip File Manager"));
    assert_eq!(there("VideoLAN.VLC"), None);
}
