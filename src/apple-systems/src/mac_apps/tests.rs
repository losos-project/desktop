use super::*;

/// A macOS of one empty folder, which goes when the test ends.
struct Mac(MacApps);

impl Mac {
    fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("mac-apps-{name}-{}", std::process::id()));
        let root = home.join("root");
        fs::create_dir_all(root.join("Users/darwin")).unwrap();
        Self(MacApps { home, root })
    }
}

impl Drop for Mac {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0.home).unwrap();
    }
}

#[test]
fn a_link_does_not_lead_out_of_macos() {
    let mac = Mac::new("link");
    let downloads = mac.0.root.join("Users/darwin/Downloads");
    assert!(mac.0.downloads().is_err());
    std::os::unix::fs::symlink("/tmp", &downloads).unwrap();
    assert!(mac.0.downloads().unwrap_err().ends_with("is a link"));
    fs::remove_file(&downloads).unwrap();
    fs::create_dir(&downloads).unwrap();
    assert!(mac.0.downloads().is_ok());
}

#[test]
fn a_file_that_is_there_already_stays() {
    let mac = Mac::new("there");
    let downloads = mac.0.root.join("Users/darwin/Downloads");
    fs::create_dir(&downloads).unwrap();
    let there = downloads.join("App.dmg");
    fs::write(&there, "the person's").unwrap();
    let from = mac.0.home.join("App.dmg");
    fs::write(&from, "another").unwrap();
    assert!(mac.0.install(&from).is_err());
    assert_eq!(fs::read_to_string(there).unwrap(), "the person's");
}

#[test]
fn says_why_there_are_no_apps() {
    let there = MacApps::reason(b"dmg exists\nerror file exists\n");
    assert!(there.ends_with("of that name already"));
    assert!(MacApps::reason(b"").ends_with("with apps"));
}
