//! The entries in the user's applications directory, written and removed.

use std::io;
use std::path::{Path, PathBuf};

use losos_boxes::ENTRY_PREFIX;
use miette::{miette, IntoDiagnostic, Result, WrapErr};

/// `$XDG_DATA_HOME/applications`, which derisk reads before the system's.
pub(super) fn entries_dir() -> Result<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or_else(|| miette!("neither XDG_DATA_HOME nor HOME is set"))?;
    Ok(data.join("applications"))
}

/// Writes `text` as the entry `file` in `dir`, whole or not at all.
pub(super) fn write_entry(dir: &Path, file: &str, text: &str) -> Result<()> {
    let path = dir.join(file);
    let partial = dir.join(format!(".{file}.partial"));
    std::fs::write(&partial, text)
        .and_then(|()| std::fs::rename(&partial, &path))
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot write {}", path.display()))
}

/// Removes every entry `watch` wrote.
pub(super) fn clear(dir: &Path) -> Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).into_diagnostic(),
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(ENTRY_PREFIX) && name.ends_with(".desktop") {
            remove(&entry.path())?;
        }
    }
    Ok(())
}

pub(super) fn remove(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot remove {}", path.display())),
        _ => Ok(()),
    }
}
