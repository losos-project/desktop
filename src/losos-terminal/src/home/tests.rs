use super::*;

/// A person's home, with these folders in it.
fn home(shared: Shared, folders: &[&str]) -> (tempfile::TempDir, Home) {
    let folder = tempfile::tempdir().unwrap();
    for name in folders {
        std::fs::create_dir_all(folder.path().join(name)).unwrap();
    }
    std::fs::write(folder.path().join("letter.txt"), "").unwrap();
    let home = Home::new(folder.path(), shared);
    (folder, home)
}

#[test]
fn only_visible_folders_are_shared() {
    let (_folder, home) = home(Shared::Folders, &["Projects", ".ssh", ".config"]);
    assert_eq!(home.folders(), ["Projects"]);
    home.prepare().unwrap();
    assert!(home.own().join("Projects").is_dir());
    let (_folder, none) = self::home(Shared::None, &["Projects"]);
    assert_eq!(none.folders(), [] as [std::ffi::OsString; 0]);
    assert_eq!(none.base(), none.own());
}

#[test]
fn the_place_of_a_folder_goes_with_it() {
    let (folder, home) = home(Shared::Folders, &["Old", "Music"]);
    home.prepare().unwrap();
    std::fs::remove_dir(folder.path().join("Old")).unwrap();
    std::fs::create_dir_all(home.own().join("Kept")).unwrap();
    std::fs::write(home.own().join("Kept/file"), "").unwrap();
    home.prepare().unwrap();
    assert!(!home.own().join("Old").exists());
    assert!(home.own().join("Music").exists());
    assert!(home.own().join("Kept/file").exists());
}

#[test]
fn a_folder_of_the_containers_has_its_path_outside() {
    let (folder, home) = home(Shared::Folders, &["Projects"]);
    let theirs = folder.path();
    let outside = |path: &str| home.outside(&theirs.join(path));
    assert_eq!(outside("Projects/a"), Some(theirs.join("Projects/a")));
    assert_eq!(outside(""), Some(theirs.join("")));
    assert_eq!(outside(".ssh"), Some(home.own().join(".ssh")));
    assert_eq!(outside("made"), Some(home.own().join("made")));
    assert_eq!(outside("Projects/../.ssh"), None);
    assert_eq!(home.outside(Path::new("/tmp/a")), None);
    let all = Home::new(theirs, Shared::All);
    assert_eq!(all.outside(&theirs.join(".ssh")), Some(theirs.join(".ssh")));
}
