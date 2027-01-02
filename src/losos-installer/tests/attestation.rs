//! The attestation's check, with `cmp` for the program the ISO carries: it
//! takes a manifest whose attestation holds the same text.
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use losos_installer::attestation::Attestation;
use losos_installer::install::verify_release;
use losos_installer::stage::Staged;

/// A release disk.
struct Disk(PathBuf);

impl Disk {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let dir = std::env::temp_dir().join(format!("losos-attest-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (file, text) in files {
            fs::write(dir.join(file), text).unwrap();
        }
        Self(dir)
    }

    fn files(&self) -> BTreeMap<String, Staged> {
        losos_installer::held::Held { dir: &self.0 }
            .files()
            .unwrap()
    }

    fn check(&self, program: &str) -> Result<(), String> {
        let (events, _log) = std::sync::mpsc::channel();
        let path = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join(program))
            .find(|path| path.exists())
            .unwrap_or_else(|| self.0.join(program));
        Attestation::by(&path).check(&self.files(), &events)
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_release_disk_may_carry_the_attestation() {
    let name = Attestation::file_name();
    let right = Disk::new("right", &[("SHA256SUMS", "sums"), (name, "sums")]);
    right.check("cmp").unwrap();
    let wrong = Disk::new("wrong", &[("SHA256SUMS", "sums"), (name, "other")]);
    let refusal = wrong.check("cmp").unwrap_err();
    assert!(refusal.contains(name), "{refusal}");
}

#[test]
fn a_release_without_one_is_refused() {
    let disk = Disk::new("none", &[("SHA256SUMS", "sums")]);
    assert!(disk.check("cmp").is_err());
    assert!(Disk::new("empty", &[]).check("cmp").is_err());
}

#[test]
fn an_iso_that_does_not_ask_for_one_takes_the_release() {
    let disk = Disk::new("unasked", &[("SHA256SUMS", "sums")]);
    disk.check("no-such-program").unwrap();
    symlink("/no/such/program", disk.0.join("dangling")).unwrap();
    assert!(disk.check("dangling").is_err());
}

#[test]
fn the_copy_need_not_be_in_the_manifest() {
    let (events, _log) = std::sync::mpsc::channel();
    let disk = Disk::new(
        "listed",
        &[("SHA256SUMS", ""), (Attestation::file_name(), "")],
    );
    let verify = || verify_release(&disk.0, &disk.0.join("no-keys"), &disk.0, &events);
    verify().unwrap();
    fs::write(disk.0.join("other"), "").unwrap();
    assert!(verify().is_err());
}
