//! The saved networks on disk: a directory with one file for each.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::Saved;

/// The saved networks in `dir`.
#[must_use]
pub fn load(dir: &Path) -> Vec<Saved> {
    let mut all: Vec<Saved> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "conf"))
        .filter_map(|e| Saved::from_text(&std::fs::read_to_string(e.path()).ok()?))
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

fn path(dir: &Path, uuid: &str) -> PathBuf {
    dir.join(format!("{uuid}.conf"))
}

/// Writes `saved` to `dir`, durably: a network that was just joined is
/// there after the machine is switched off.
///
/// # Errors
/// When the file cannot be written, put in place or synced.
pub fn store(dir: &Path, saved: &Saved) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let target = path(dir, &saved.uuid);
    let partial = target.with_extension("partial");
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&partial)?;
        file.write_all(saved.to_text().as_bytes())?;
        file.sync_all()?;
    }
    std::fs::rename(&partial, &target)?;
    std::fs::File::open(dir)?.sync_all()
}

/// Removes the saved network `uuid` from `dir`.
///
/// # Errors
/// When a file that is there cannot be removed, or `dir` cannot be synced.
pub fn remove(dir: &Path, uuid: &str) -> io::Result<()> {
    match std::fs::remove_file(path(dir, uuid)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => std::fs::File::open(dir)?.sync_all(),
    }
}
