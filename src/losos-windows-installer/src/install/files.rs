//! A release's files, fetched and checked before the disk is touched.
use std::path::{Path, PathBuf};

use miette::Result;

use super::Console;
use crate::release::{File, Release, Source, sha256_file};

/// The release's files, checked and on local disk.
pub struct Files {
    pub uki: PathBuf,
    pub usr: PathBuf,
    pub verity: PathBuf,
}

/// The local copies of a release's three files, each checked against its
/// line in the signed SHA256SUMS before it is used.
///
/// # Errors
/// When a file cannot be fetched or does not have its listed hash.
pub fn fetch_files(
    source: &Source,
    release: &Release,
    cache: &Path,
    report: &mut Console,
) -> Result<Files> {
    let mut get = |file: &File| -> Result<PathBuf> {
        report.step(&format!("Getting {}", file.name));
        let path = source.fetch(&file.name, cache)?;
        let total = std::fs::metadata(&path).map_or(0, |m| m.len());
        let hash = sha256_file(&path, |done| report.progress(done, total))?;
        if !hash.eq_ignore_ascii_case(&file.sha256) {
            // A bad download is not kept to be resumed from.
            if source.downloads() {
                let _ = std::fs::remove_file(&path);
            }
            miette::bail!("{} does not match the release's SHA256SUMS", file.name);
        }
        Ok(path)
    };
    Ok(Files {
        uki: get(&release.uki)?,
        verity: get(&release.verity.file)?,
        usr: get(&release.usr.file)?,
    })
}
