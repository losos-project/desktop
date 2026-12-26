//! The one rule for names inside an extension: none leads out of its
//! directory.

use std::path::{Component, Path, PathBuf};

use super::Error;

/// `name` as a path with no `..`, no root and no drive: an archive from the
/// web does not get to write outside its directory.
///
/// # Errors
/// When `name` has one of those, or is empty.
pub fn safe_relative(name: &str) -> Result<PathBuf, Error> {
    let path = Path::new(name);
    let mut relative = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => relative.push(part),
            Component::CurDir => {}
            _ => return Err(Error::Path(name.to_string())),
        }
    }
    if relative.as_os_str().is_empty() {
        return Err(Error::Path(name.to_string()));
    }
    Ok(relative)
}

/// The real path of `name` inside `dir`, when it is a file that stays there:
/// no `..`, root or drive in `name`, and no link in it that leads out. An
/// extension reaches its own files and no others.
#[must_use]
pub fn contained(dir: &Path, name: &str) -> Option<PathBuf> {
    let relative = safe_relative(name.trim_start_matches('/')).ok()?;
    let root = dir.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    path.starts_with(&root).then_some(path)
}
