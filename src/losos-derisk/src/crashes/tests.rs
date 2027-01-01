use super::Crashes;

#[test]
fn a_crash_is_noted_where_it_can_be() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("file"), "").unwrap();
    // Nothing can be made below a file, as in a home that is not there.
    let none = folder.path().join("file");
    let crashes = Crashes::in_folders([none.clone(), folder.path().join("login")]);
    assert!(!crashes.has("abc"));
    crashes.add("abc");
    assert!(crashes.has("abc"));
    assert!(!crashes.has("ab"));

    let nowhere = Crashes::in_folders([none]);
    nowhere.add("abc");
    assert!(!nowhere.has("abc"));
}
