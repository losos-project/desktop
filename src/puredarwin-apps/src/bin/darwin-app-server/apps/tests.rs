//! Apps found on a made-up disk.

use std::fs;

use super::*;

/// A folder of made-up apps, gone when the test is.
struct Disk(PathBuf);

impl Disk {
    fn new() -> Self {
        let folder = format!("darwin-app-server-{}", std::process::id());
        Self(std::env::temp_dir().join(folder))
    }

    fn app(&self, file: &str, keys: &str) {
        let contents = self.0.join(file).join("Contents");
        fs::create_dir_all(contents.join("Resources")).unwrap();
        fs::write(contents.join("Resources/Icon.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        let plist = format!("<plist version=\"1.0\"><dict>{keys}</dict></plist>");
        fs::write(contents.join("Info.plist"), plist).unwrap();
    }

    fn text(key: &str, value: &str) -> String {
        format!("<key>{key}</key><string>{value}</string>")
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn only_apps_with_windows_are_listed() {
    let disk = Disk::new();
    let id = |id: &str| Disk::text("CFBundleIdentifier", id);
    let editor = [
        id("org.x.Editor"),
        Disk::text("CFBundleName", "Text Editor"),
        Disk::text("CFBundleExecutable", "TextEditor"),
        Disk::text("CFBundleIconFile", "Icon.png"),
    ];
    disk.app("Text Editor.app", &editor.concat());
    disk.app("Calculator.app", &id("org.x.Calculator"));
    disk.app(".Hidden.app", &id("org.x.Hidden"));
    let agent = id("org.x.Agent") + "<key>LSUIElement</key><true/>";
    disk.app("Agent.app", &agent);
    disk.app("Not an app", &id("org.x.Folder"));

    let apps = Apps::within([disk.0.clone(), disk.0.clone()].into_iter());
    let listed = apps.listed();
    let names: Vec<_> = listed.iter().map(|app| app.name.as_str()).collect();
    assert_eq!(names, ["Calculator", "Text Editor"]);
    assert_eq!(listed[0].icon, None);
    assert_eq!(listed[1].icon.as_deref(), Some("iVBORw0KGgo="));
    let program = apps.find("org.x.Editor").unwrap().program();
    assert!(program.ends_with("Text Editor.app/Contents/MacOS/TextEditor"));
    assert!(apps.find("org.x.Agent").is_none());
}
