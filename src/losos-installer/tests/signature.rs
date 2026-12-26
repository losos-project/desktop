//! The release key's check, with `cmp` for the program the ISO carries: it
//! takes a manifest whose signature file holds the same text.
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use losos_installer::signature::{ReleaseKey, SIGNATURE};
use losos_installer::stage::{self, Staged};

/// A release and the work directory it is checked in.
struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("losos-signature-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("work")).unwrap();
        let cmp = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join("cmp"))
            .find(|path| path.exists());
        symlink(cmp.unwrap(), dir.join("release-signed")).unwrap();
        Fixture { dir }
    }

    fn files(&self, contents: &[(&str, &str)]) -> BTreeMap<String, Staged> {
        contents
            .iter()
            .map(|(name, text)| {
                let path = self.dir.join(name);
                fs::write(&path, text).unwrap();
                let staged = Staged {
                    paths: vec![path],
                    size: text.len() as u64,
                };
                ((*name).to_owned(), staged)
            })
            .collect()
    }

    fn check(&self, program: &str, files: &mut BTreeMap<String, Staged>) -> Result<(), String> {
        let (events, _log) = std::sync::mpsc::channel();
        let program = self.dir.join(program);
        ReleaseKey { program: &program }.check(files, &self.dir.join("work"), &events)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_signed_manifest_is_served_as_the_copy_that_was_checked() {
    let release = Fixture::new("signed");
    let mut files = release.files(&[("SHA256SUMS", "sums"), (SIGNATURE, "sums")]);
    release.check("release-signed", &mut files).unwrap();
    // The release disk changing afterwards changes nothing sysupdate reads.
    fs::write(release.dir.join("SHA256SUMS"), "other").unwrap();
    let served = fs::read_to_string(&files["SHA256SUMS"].paths[0]).unwrap();
    assert_eq!(served, "sums");
}

#[test]
fn a_manifest_the_key_did_not_sign_is_refused() {
    let release = Fixture::new("refused");
    let mut stranger = release.files(&[("SHA256SUMS", "sums"), (SIGNATURE, "other")]);
    let refusal = release.check("release-signed", &mut stranger).unwrap_err();
    assert!(refusal.contains("not signed"), "{refusal}");
    let mut unsigned = release.files(&[("SHA256SUMS", "sums")]);
    let refusal = release.check("release-signed", &mut unsigned).unwrap_err();
    assert!(refusal.contains(SIGNATURE), "{refusal}");
}

#[test]
fn an_iso_without_a_key_leaves_the_check_to_gpg() {
    let release = Fixture::new("no-key");
    let mut unsigned = release.files(&[("SHA256SUMS", "sums")]);
    release.check("no-such-program", &mut unsigned).unwrap();
}

#[test]
fn a_program_that_cannot_be_run_refuses_every_release() {
    let release = Fixture::new("dangling");
    symlink("/no/such/program", release.dir.join("dangling")).unwrap();
    let mut files = release.files(&[("SHA256SUMS", "sums"), (SIGNATURE, "sums")]);
    assert!(release.check("dangling", &mut files).is_err());
}

#[test]
fn a_release_listed_without_a_signature_is_refused_before_anything_is_fetched() {
    let release = Fixture::new("listed");
    let files = stage::index_files("SHA256SUMS 1 https://g.example/SHA256SUMS-x86_64\n");
    let (events, log) = std::sync::mpsc::channel();
    let program = release.dir.join("release-signed");
    let refusal = ReleaseKey { program: &program }
        .check_listed(&files, &release.dir.join("work"), &events)
        .unwrap_err();
    assert!(refusal.contains(SIGNATURE), "{refusal}");
    drop(events);
    assert_eq!(log.iter().count(), 0);
}

#[test]
fn the_signature_is_fetched_when_the_release_has_one() {
    let mut files = stage::index_files(
        "SHA256SUMS 1 https://g.example/SHA256SUMS-x86_64\n\
         SHA256SUMS.gpg 1 https://g.example/SHA256SUMS-x86_64.gpg\n\
         SHA256SUMS.sig 64 https://g.example/SHA256SUMS-x86_64.sig\n\
         os_1.0_x86_64.efi 1 https://g.example/os_1.0_x86_64.efi\n",
    );
    let patterns = ["os_@v_x86_64.efi".to_owned()];
    let wanted = stage::wanted(&files, &patterns, None).unwrap();
    assert_eq!(wanted[SIGNATURE], files[SIGNATURE]);
    files.remove(SIGNATURE);
    assert!(stage::wanted(&files, &patterns, None).is_ok());
}
