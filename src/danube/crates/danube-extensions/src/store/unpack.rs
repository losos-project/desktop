//! Getting a package's files into a directory: out of a zip, out of a
//! folder, and up a level when the zip was made of one.

use std::fs;
use std::io::{self, Cursor};
use std::path::Path;

use super::{safe_relative, Error};

/// Unpacks `zip` into `into`, refusing entries that would land outside it.
/// The zip crate's own `enclosed_name` would refuse them too, but
/// [`safe_relative`] is what inline.rs and the runtime check names with, so
/// one rule decides for all three.
pub(super) fn extract(zip: &[u8], into: &Path) -> Result<(), Error> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let target = into.join(safe_relative(&entry.name()?)?);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut entry, &mut fs::File::create(&target)?)?;
    }
    Ok(())
}

/// When `dir` holds one directory and nothing else, its contents move up
/// and it goes.
pub(super) fn hoist_single_directory(dir: &Path) -> Result<(), Error> {
    if dir.join("manifest.json").exists() {
        return Ok(());
    }
    let entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    let [only] = entries.as_slice() else {
        return Ok(());
    };
    let inner = only.path();
    if !inner.is_dir() || !inner.join("manifest.json").exists() {
        return Ok(());
    }
    // Moved aside first: a child named like its parent would otherwise
    // collide on the way up.
    let aside = dir.join(".hoisting");
    fs::rename(&inner, &aside)?;
    for entry in fs::read_dir(&aside)? {
        let entry = entry?;
        fs::rename(entry.path(), dir.join(entry.file_name()))?;
    }
    fs::remove_dir(&aside)?;
    Ok(())
}

pub(super) fn copy_tree(from: &Path, to: &Path) -> Result<(), Error> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
        // Symlinks are left behind: one pointing outside the extension
        // would otherwise serve that file at chrome-extension://.
    }
    Ok(())
}
