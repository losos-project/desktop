//! Apps found on a made-up disk.

use super::*;

/// Folders of made-up entries, gone when the test is.
struct Disk(PathBuf);

impl Disk {
    fn new() -> Self {
        let folder = format!("linux-app-server-apps-{}", std::process::id());
        Self(std::env::temp_dir().join(folder))
    }

    fn entry(&self, file: &str, name: &str, more: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = format!("[Desktop Entry]\nType=Application\nName={name}\nExec=x\n{more}\n");
        fs::write(path, text).unwrap();
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_first_folder_wins_also_when_it_hides_an_app() {
    let disk = Disk::new();
    disk.entry("local/applications/foot.desktop", "Ubuntu Terminal", "");
    disk.entry(
        "local/applications/footclient.desktop",
        "Client",
        "NoDisplay=true",
    );
    disk.entry("share/applications/foot.desktop", "Foot", "");
    disk.entry("share/applications/footclient.desktop", "Foot Client", "");
    disk.entry("share/applications/kde/okular.desktop", "Okular", "");
    disk.entry("share/applications/mimeinfo.cache", "Not an app", "");
    let folders = ["local", "share", "missing"].map(|name| disk.0.join(name));
    let apps = Apps::within(&folders, |_| true);
    let names: Vec<_> = apps
        .0
        .iter()
        .map(|(id, entry)| (id.as_str(), entry.name()))
        .collect();
    assert_eq!(
        names,
        [("foot", "Ubuntu Terminal"), ("kde-okular", "Okular")]
    );
    assert!(apps.find("footclient").is_none());
}
