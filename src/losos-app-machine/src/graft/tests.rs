use super::*;

/// Mounting takes namespaces that a build does not have. nixos/tests/flatpak
/// has the rest.
#[test]
fn what_the_app_has_of_its_own_stays() {
    let app = tempfile::tempdir().unwrap();
    let settings = app.path().join("etc/wolf");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(settings.join("policies.json"), "{}").unwrap();
    let error = Graft::put(Path::new("/"), &settings).unwrap_err();
    assert!(error.to_string().contains("of its own"), "{error}");
}

#[test]
fn a_link_is_not_followed() {
    let app = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink("/tmp", app.path().join("etc")).unwrap();
    let error = Graft::put(Path::new("/"), &app.path().join("etc")).unwrap_err();
    assert!(error.to_string().contains("no folder"), "{error}");
}

#[test]
fn only_an_empty_file_is_blank() {
    let app = tempfile::tempdir().unwrap();
    std::fs::write(app.path().join("full"), "{}").unwrap();
    std::fs::write(app.path().join(".placeholder"), "").unwrap();
    std::fs::create_dir(app.path().join("folder")).unwrap();
    std::os::unix::fs::symlink(".placeholder", app.path().join("link")).unwrap();
    let entries = Graft::entries(app.path()).unwrap();
    let blank = entries.iter().filter(|entry| Graft::is_blank(entry));
    let names: Vec<_> = blank.map(DirEntry::file_name).collect();
    assert_eq!(names, [".placeholder"]);
}
