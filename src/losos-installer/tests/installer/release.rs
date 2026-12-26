//! A release on a disk, checked against its sums and signature.
use losos_installer::{held, install};

use crate::scratch::Scratch;

#[test]
fn a_release_disk_is_served_by_name_without_its_links() {
    let dir = Scratch::new("held");
    dir.write("release/SHA256SUMS", "sums");
    dir.write("release/one.efi", "hello\n");
    std::os::unix::fs::symlink("/etc/hostname", dir.0.join("release/two.efi")).unwrap();
    let release = dir.0.join("release");
    let files = held::Held { dir: &release }.files().unwrap();
    assert_eq!(files.keys().collect::<Vec<_>>(), ["SHA256SUMS", "one.efi"]);
    assert_eq!(files["one.efi"].size, 6);
    assert_eq!(files["one.efi"].paths, [release.join("one.efi")]);
}

#[test]
fn sums_parse_in_both_forms() {
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    let text = format!("{a}  one.raw.xz\n{b} *two.efi\nnot a line\n");
    assert_eq!(
        install::parse_sums(&text),
        [(a, "one.raw.xz".to_owned()), (b, "two.efi".to_owned())]
    );
}

#[test]
fn a_release_is_checked_file_by_file() {
    let dir = Scratch::new("verify");
    let (tx, _rx) = std::sync::mpsc::channel();
    let pubring = dir.0.join("no-such-pubring.gpg");
    // sha256("hello\n")
    let hello = "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03";
    dir.write("release/one.efi", "hello\n");
    dir.write("release/SHA256SUMS", &format!("{hello}  one.efi\n"));
    assert!(install::has_release(&dir.0.join("release")));
    install::verify_release(&dir.0.join("release"), &pubring, &dir.0, &tx).unwrap();

    dir.write("release/one.efi", "tampered\n");
    assert!(install::verify_release(&dir.0.join("release"), &pubring, &dir.0, &tx).is_err());

    dir.write("release/one.efi", "hello\n");
    dir.write("release/extra.efi", "hello\n");
    assert!(install::verify_release(&dir.0.join("release"), &pubring, &dir.0, &tx).is_err());
    assert!(!install::has_release(&dir.0.join("templates")));
}

#[test]
fn a_release_without_its_signature_is_refused_when_a_key_is_installed() {
    let dir = Scratch::new("unsigned");
    let (tx, _rx) = std::sync::mpsc::channel();
    let hello = "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03";
    dir.write("release/one.efi", "hello\n");
    dir.write("release/SHA256SUMS", &format!("{hello}  one.efi\n"));
    dir.write("import-pubring.pgp", "a keyring");
    let pubring = dir.0.join("import-pubring.pgp");
    assert!(install::verify_release(&dir.0.join("release"), &pubring, &dir.0, &tx).is_err());
}
