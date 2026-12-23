use std::path::Path;

use crate::{Files, Job, Tag, Token};
use losos_vm_call::encode_args;

fn args(all: &[&str]) -> Vec<String> {
    all.iter().map(|&arg| arg.to_owned()).collect()
}

#[test]
fn a_file_to_install_from_goes_along() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("org.gimp.GIMP.flatpakref");
    std::fs::write(&local, "[Flatpak Ref]\n").unwrap();
    let token = Token::new().unwrap();
    let files = Files::pick(args(&["install", "-y", local.to_str().unwrap()]), &token);
    assert_eq!(files.local, [local]);
    let there = files.args[2].clone();
    assert!(there.starts_with(&token.directory()), "{there}");
    assert!(there.ends_with("/0/org.gimp.GIMP.flatpakref"), "{there}");

    let mut wire = Vec::new();
    files.send(&mut wire).unwrap();
    Tag::Args
        .send(&mut wire, &encode_args(&files.args))
        .unwrap();
    let job = Job::receive(token, &mut wire.as_slice()).unwrap();
    assert_eq!(job.args, files.args);
    assert_eq!(std::fs::read(&there).unwrap(), b"[Flatpak Ref]\n");
    drop(job);
    assert!(!Path::new(&there).exists());
}

#[test]
fn every_other_argument_stays_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("photo.png");
    std::fs::write(&photo, "").unwrap();
    let given = args(&[
        "run",
        "org.gimp.GIMP",
        photo.to_str().unwrap(),
        "missing.flatpakref",
        "https://dl.flathub.org/repo/flathub.flatpakrepo",
        "$HOME %h",
    ]);
    let files = Files::pick(given.clone(), &Token::new().unwrap());
    assert_eq!(files.args, given);
    assert!(files.local.is_empty());
}

#[test]
fn a_name_that_leaves_its_directory_is_refused() {
    for name in ["../x.flatpakref", "", "/etc/x.flatpakref"] {
        let mut wire = Vec::new();
        Tag::File.send(&mut wire, name.as_bytes()).unwrap();
        assert!(Job::receive(Token::new().unwrap(), &mut wire.as_slice()).is_err());
    }
}
