//! A release in a directory, checked against its signature and its
//! `SHA256SUMS`.
use std::fs;
use std::path::Path;
use std::sync::mpsc::Sender;

use super::{Event, command};
use crate::attestation::Attestation;
use crate::signature::SIGNATURE;

/// The manifest and what vouches for it, which it does not list itself.
pub(super) const MANIFEST: [&str; 4] = [
    "SHA256SUMS",
    "SHA256SUMS.gpg",
    SIGNATURE,
    Attestation::file_name(),
];

/// Where the release signing key is, as sysupdate itself reads it.
pub(super) const PUBRING: &str = "/etc/systemd/import-pubring.pgp";

/// Whether `dir` holds a release to install from.
#[must_use]
pub fn has_release(dir: &Path) -> bool {
    dir.join("SHA256SUMS").is_file()
}

/// Checks a release directory as sysupdate checks a download: SHA256SUMS
/// signed by the release key, and every file beside it with its listed hash.
///
/// # Errors
/// When the signature or a hash is wrong, or one of them is missing.
pub fn verify_release(
    dir: &Path,
    pubring: &Path,
    work: &Path,
    events: &Sender<Event>,
) -> Result<(), String> {
    // The files can change after this (a release disk is another machine's to
    // write), so what installs them checks them again
    // (`super::transfers::from_mirror`).
    let sums = dir.join("SHA256SUMS");
    let sums_text = sums.to_string_lossy().into_owned();
    let signature = dir.join("SHA256SUMS.gpg");
    if pubring.exists() && signature.is_file() {
        let home = work.join("gnupg");
        fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
        let signature_text = signature.to_string_lossy().into_owned();
        // The options systemd-pull passes: only the given keyring, and any
        // key in it is trusted, since being in it is what trust means here.
        command(
            "gpg",
            &[
                "--homedir",
                &home.to_string_lossy(),
                "--no-options",
                "--no-default-keyring",
                "--no-auto-key-locate",
                "--no-auto-check-trustdb",
                "--batch",
                "--trust-model=always",
                &format!("--keyring={}", pubring.display()),
                "--verify",
                &signature_text,
                &sums_text,
            ],
            false,
            events,
        )?;
    } else if pubring.exists() {
        // The hashes come from the same place as the files: with a key on
        // the system, a release that is not signed is not this release.
        return Err("SHA256SUMS.gpg is missing, so the release is not signed".into());
    } else {
        let _ = events.send(Event::Line(format!(
            "{} is missing, so the release's signature is not checked",
            pubring.display()
        )));
    }

    let listed = parse_sums(&fs::read_to_string(&sums).map_err(|e| format!("{sums_text}: {e}"))?);
    let mut names: Vec<String> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !MANIFEST.contains(&name.as_str()))
        .collect();
    names.sort();
    for name in names {
        // Refused rather than skipped: sysupdate would install a file that is
        // not listed all the same if its name matched.
        let Some(expected) = listed.iter().find(|(_, n)| *n == name).map(|(h, _)| h) else {
            return Err(format!("{name} is not in the release's SHA256SUMS"));
        };
        let path = dir.join(&name).to_string_lossy().into_owned();
        let out = command("sha256sum", &[&path], true, events)?;
        let actual = out.split_whitespace().next().unwrap_or_default();
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!("{name} does not match the release's SHA256SUMS"));
        }
        let _ = events.send(Event::Line(format!("{name}: OK")));
    }
    Ok(())
}

/// The (hash, file name) pairs of a SHA256SUMS file, in either of
/// sha256sum's text (`hash  name`) or binary (`hash *name`) forms.
#[must_use]
pub fn parse_sums(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (hash, name) = line.split_once(' ')?;
            let name = name.strip_prefix([' ', '*']).unwrap_or(name);
            (hash.len() == 64 && !name.is_empty()).then(|| (hash.to_owned(), name.to_owned()))
        })
        .collect()
}
