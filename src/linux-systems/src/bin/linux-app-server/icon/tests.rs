//! Icons found on a made-up disk.

use super::*;

/// A folder of made-up icons, gone when the test is.
struct Disk(PathBuf);

impl Disk {
    fn new() -> Self {
        let folder = format!("linux-app-server-icons-{}", std::process::id());
        Self(std::env::temp_dir().join(folder))
    }

    fn icon(&self, file: &str, bytes: &str) -> PathBuf {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, [b"\x89PNG\r\n\x1a\n", bytes.as_bytes()].concat()).unwrap();
        path
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_best_size_is_taken_and_names_may_be_files() {
    let disk = Disk::new();
    disk.icon("icons/hicolor/48x48/apps/app.png", "small");
    disk.icon("icons/hicolor/128x128/apps/app.png", "right");
    disk.icon("pixmaps/old.png", "old");
    let own = disk.icon("opt/own.png", "own");
    let icons = Icons {
        folders: vec![disk.0.clone()],
        drawn: disk.0.join("drawn"),
    };
    let ends = |name: &str, end: &str| {
        icons
            .png(name)
            .is_some_and(|png| png.ends_with(end.as_bytes()))
    };
    assert!(ends("app", "right"));
    assert!(ends("old.png", "old"));
    assert!(ends(own.to_str().unwrap(), "own"));
    assert_eq!(icons.png("missing"), None);
}
