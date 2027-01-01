use std::fs;
use std::path::Path;

use super::Place;

fn place(root: &Path) -> Place {
    let place = Place::at(root);
    fs::create_dir_all(place.run()).unwrap();
    fs::create_dir_all(place.app()).unwrap();
    place
}

#[test]
fn a_version_is_in_use_while_its_files_are_there() {
    let root = tempfile::tempdir().unwrap();
    let place = place(root.path());
    place.use_version("abc").unwrap();
    assert_eq!(place.used(), None);
    fs::write(place.app().join(".ref"), "").unwrap();
    assert_eq!(place.used().as_deref(), Some("abc"));
}

#[test]
fn a_failed_version_is_not_used_again() {
    let root = tempfile::tempdir().unwrap();
    let place = place(root.path());
    fs::write(place.app().join(".ref"), "").unwrap();
    place.use_version("abc").unwrap();

    place.fail(Some("success")).unwrap();
    assert!(!place.has_failed("abc"));
    assert!(place.used().is_some());

    place.fail(Some("exit-code")).unwrap();
    assert!(place.has_failed("abc"));
    assert!(!place.has_failed("ab"));
    assert_eq!(place.used(), None);

    // Nothing is in use, so nothing failed.
    place.fail(None).unwrap();
    place.use_version("def").unwrap();
    place.fail(None).unwrap();
    assert!(place.has_failed("abc") && place.has_failed("def"));
}

#[test]
fn the_checks_line_is_a_whole_path() {
    let root = tempfile::tempdir().unwrap();
    let place = place(root.path());
    assert_eq!(place.checked(), None);
    let file = place.run().join("files");
    fs::write(&file, "").unwrap();
    assert_eq!(place.checked(), None);
    fs::write(&file, "files\n").unwrap();
    assert_eq!(place.checked(), None);
    fs::write(&file, "/var/lib/flatpak/files\n").unwrap();
    assert_eq!(
        place.checked().as_deref(),
        Some(Path::new("/var/lib/flatpak/files"))
    );
}
