//! `losos-portal become`: root's rights are gone before a file is touched.

use std::fs;
use std::os::unix::fs::{chown, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A folder anyone may look into, with the program and files for others.
struct Host(PathBuf);

impl Host {
    fn new(name: &str) -> Host {
        let folder = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        // The person cannot reach a build folder in root's home.
        fs::copy(env!("CARGO_BIN_EXE_losos-portal"), folder.join("program")).unwrap();
        Host(folder)
    }

    fn is_root(&self) -> bool {
        fs::metadata(&self.0).unwrap().uid() == 0
    }

    /// A file of root's that `group` may read too.
    fn file(&self, name: &str, group: u32) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, name).unwrap();
        chown(&path, None, Some(group)).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        path
    }

    fn read_as(&self, identity: [&str; 3], path: &Path) -> Output {
        Command::new(self.0.join("program"))
            .arg("become")
            .args(identity)
            .arg("read")
            .arg(path)
            .env_clear()
            .output()
            .unwrap()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_helper_reads_what_the_persons_groups_may_and_no_more() {
    let host = Host::new("losos-portal-become");
    if !host.is_root() {
        return;
    }
    let person = ["61234", "61234", "61234,61235"];
    for group in [61234, 61235] {
        let read = host.read_as(person, &host.file("theirs", group));
        assert_eq!(read.stdout, b"file\ntheirs", "{read:?}");
    }
    let read = host.read_as(person, &host.file("roots", 0));
    assert!(!read.status.success() && read.stdout.is_empty(), "{read:?}");
    // In the group by nothing but the caller's word for it.
    let read = host.read_as(["61234", "61234", "61234"], &host.file("others", 61235));
    assert!(!read.status.success() && read.stdout.is_empty(), "{read:?}");
}

#[test]
fn nothing_runs_when_the_person_cannot_be_become() {
    let host = Host::new("losos-portal-refused");
    let anyones = host.0.join("anyones");
    fs::write(&anyones, "hi").unwrap();
    // The last uid stands for "no change" and is never anyone's.
    let nobody = u32::MAX.to_string();
    for identity in [[nobody.as_str(), "61234", "61234"], ["61234", "61234", ""]] {
        let read = host.read_as(identity, &anyones);
        assert!(!read.status.success() && read.stdout.is_empty(), "{read:?}");
    }
}
