//! A release's `SHA256SUMS`: the newest version it lists whole, and a file's
//! hash to compare with it.
use std::cmp::Ordering;
use std::fs;
use std::io::Read;
use std::path::Path;

use miette::{IntoDiagnostic, Result, WrapErr, miette};
use sha2::{Digest, Sha256};

use super::{Arch, File, Release, Slot};
use crate::guid::Guid;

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

/// The newest version in `sums` for which all three files are there.
///
/// # Errors
/// When no version has all three.
pub fn newest(sums: &str, id: &str, arch: &Arch) -> Result<Release> {
    let lines = parse_sums(sums);
    let prefix = format!("{id}_");
    let file = |name: &str, hash: &str| File {
        name: name.to_owned(),
        sha256: hash.to_owned(),
    };
    let mut releases: Vec<Release> = Vec::new();
    for (hash, name) in &lines {
        let Some(version) = name
            .strip_prefix(&prefix)
            .and_then(|rest| rest.strip_suffix(&format!("_{}.efi", arch.name)))
        else {
            continue;
        };
        if version.is_empty() || version.contains('_') {
            continue;
        }
        let slot = |kind: &str| {
            let head = format!("{id}_{version}_{kind}_");
            lines.iter().find_map(|(hash, name)| {
                let uuid = name.strip_prefix(&head)?.strip_suffix(".raw.xz")?;
                Some(Slot {
                    file: file(name, hash),
                    uuid: Guid::parse_str(uuid).ok()?,
                })
            })
        };
        if let (Some(usr), Some(verity)) = (slot(arch.usr), slot(arch.verity)) {
            releases.push(Release {
                version: version.to_owned(),
                uki: file(name, hash),
                usr,
                verity,
            });
        }
    }
    releases
        .into_iter()
        .max_by(|a, b| version_cmp(&a.version, &b.version))
        .ok_or_else(|| {
            miette!(
                "SHA256SUMS lists no complete {} release of {id} (a UKI, {} and {})",
                arch.name,
                arch.usr,
                arch.verity
            )
        })
}

/// Orders versions as sysupdate does, closely enough for the versions
/// options.nix allows: runs of digits compare as numbers, everything else
/// as text, so `20261007.102859` follows `20261006.235959`.
#[must_use]
pub fn version_cmp(a: &str, b: &str) -> Ordering {
    fn runs(s: &str) -> Vec<(bool, &str)> {
        let mut out = Vec::new();
        let mut start = 0;
        let bytes = s.as_bytes();
        for i in 1..=bytes.len() {
            if i == bytes.len() || bytes[i].is_ascii_digit() != bytes[start].is_ascii_digit() {
                out.push((bytes[start].is_ascii_digit(), &s[start..i]));
                start = i;
            }
        }
        out
    }
    let (ra, rb) = (runs(a), runs(b));
    for ((da, sa), (db, sb)) in ra.iter().zip(&rb) {
        let order = if *da && *db {
            let (ta, tb) = (sa.trim_start_matches('0'), sb.trim_start_matches('0'));
            ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb))
        } else {
            sa.cmp(sb)
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    ra.len().cmp(&rb.len())
}

/// The file's hash as `SHA256SUMS` spells it. `progress` gets the bytes read.
///
/// # Errors
/// When the file cannot be read.
pub fn sha256_file(path: &Path, mut progress: impl FnMut(u64)) -> Result<String> {
    let mut file = fs::File::open(path)
        .into_diagnostic()
        .wrap_err_with(|| path.display().to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    let mut done = 0;
    loop {
        let n = file
            .read(&mut buffer)
            .into_diagnostic()
            .wrap_err_with(|| path.display().to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        done += n as u64;
        progress(done);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .concat())
}
