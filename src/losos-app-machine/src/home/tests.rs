use super::*;

#[test]
fn what_the_app_kept_comes_along_once_and_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let person = Person {
        uid: 1000,
        gid: 1000,
        home: folder.path().join("home"),
        runtime: folder.path().join("run"),
    };
    let app = AppId::parse("org.gimp.GIMP").unwrap();
    let (old, new) = (person.home_for(&app), person.data(&app).join("home"));
    fs::create_dir_all(old.join(".var/app")).unwrap();
    fs::create_dir_all(old.join(".gimp")).unwrap();
    fs::create_dir_all(new.join(".gimp")).unwrap();
    fs::write(old.join(".gimp/brushes"), "old").unwrap();
    fs::write(old.join(".gimp/colours"), "old").unwrap();
    fs::write(new.join(".gimp/colours"), "new").unwrap();
    let outside = folder.path().join("outside");
    fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, new.join("Pictures")).unwrap();
    fs::create_dir(old.join("Pictures")).unwrap();
    fs::write(old.join("Pictures/a"), "").unwrap();

    Home::of(&person, &app).bring().unwrap();
    let read = |name: &str| fs::read_to_string(new.join(name)).unwrap();
    assert_eq!(read(".gimp/brushes"), "old");
    assert_eq!(read(".gimp/colours"), "new");
    assert!(!new.join(".var").exists());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);

    fs::remove_file(new.join(".gimp/brushes")).unwrap();
    Home::of(&person, &app).bring().unwrap();
    assert!(!new.join(".gimp/brushes").exists());
    assert!(old.join(".gimp/brushes").exists());
}
