use super::*;

#[test]
fn what_is_made_inside_is_linked_until_it_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    let theirs = folder.path();
    std::fs::create_dir(theirs.join("Projects")).unwrap();
    std::fs::write(theirs.join("notes"), "theirs").unwrap();
    let home = Home::new(theirs, Shared::Folders);
    home.prepare().unwrap();
    let own = home.own();
    std::fs::create_dir(own.join("cloned")).unwrap();
    std::fs::write(own.join("cloned/README"), "").unwrap();
    std::fs::create_dir(own.join(".hidden")).unwrap();
    std::fs::write(own.join("notes"), "inside").unwrap();
    let links = Links(home.clone());
    links.match_up();
    assert!(theirs.join("cloned/README").exists());
    assert!(!theirs.join(".hidden").exists());
    assert!(!theirs.join("Projects").is_symlink());
    let notes = std::fs::read_to_string(theirs.join("notes")).unwrap();
    assert_eq!(notes, "theirs");
    // Not a folder of theirs, to mount over what it links to.
    assert_eq!(home.folders(), ["Projects"]);

    std::fs::remove_dir_all(own.join("cloned")).unwrap();
    links.match_up();
    assert!(!theirs.join("cloned").is_symlink());
}
