use std::fs;
use std::path::{Path, PathBuf};

use super::Copy;
use crate::place::Place;
use crate::version::Version;

struct System(tempfile::TempDir);

impl System {
    fn new() -> Self {
        let system = Self(tempfile::tempdir().unwrap());
        fs::create_dir_all(system.place().run()).unwrap();
        fs::create_dir_all(system.place().app()).unwrap();
        system.write("flatpak/abc123/files/system/glibc", "2.42-51\n");
        system.write("flatpak/abc123/files/share/derisk/built", "200\n");
        system.write("image/share/derisk/built", "100\n");
        system
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn place(&self) -> Place {
        Place::at(self.0.path())
    }

    fn refused(&self) -> Option<String> {
        let copy = Copy::new(self.0.path().join("flatpak/abc123/files")).unwrap();
        let (place, image) = (self.place(), self.0.path().join("image"));
        let checked = copy.check(&place, &image, &Version::parse("2.42-50"));
        checked.err().map(|why| why.to_string())
    }
}

#[test]
fn a_newer_flatpak_replaces_the_images_copy() {
    assert_eq!(System::new().refused(), None);
}

#[test]
fn a_flatpak_that_cannot_work_is_refused() {
    let system = System::new();
    system.write("flatpak/abc123/files/system/glibc", "2.41\n");
    assert!(
        system
            .refused()
            .unwrap()
            .contains("older than the system's")
    );
    fs::remove_dir_all(system.0.path().join("flatpak/abc123/files/system")).unwrap();
    assert!(system.refused().unwrap().contains("no programs"));
}

#[test]
fn the_newer_copy_is_used() {
    let system = System::new();
    system.write("image/share/derisk/built", "300\n");
    assert_eq!(
        system.refused().as_deref(),
        Some("the image's copy is newer")
    );
}

#[test]
fn a_version_that_failed_is_refused() {
    let system = System::new();
    system.write("var/lib/losos-derisk/failed", "abc123\n");
    assert_eq!(system.refused().as_deref(), Some("it failed before"));
}

#[test]
fn a_version_is_the_folder_of_its_files() {
    let copy = Copy::new(PathBuf::from("/var/lib/flatpak/abc123/files")).unwrap();
    assert_eq!(copy.version(), "abc123");
    assert!(Copy::new(PathBuf::from("/files")).is_err());
    assert!(Copy::new(PathBuf::from("/a b/files")).is_err());
}

#[test]
fn a_version_without_its_lock_file_cannot_be_held() {
    let root = tempfile::tempdir().unwrap();
    assert!(Copy::lock(root.path()).is_err());
    fs::write(root.path().join(".ref"), "").unwrap();
    assert!(Copy::lock(Path::new(root.path())).is_ok());
}
