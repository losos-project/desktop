//! Paths of Linux, Android and macOS, which are SFTP's own.

use std::{
    ffi::OsStr,
    os::unix::{ffi::OsStrExt as _, fs::symlink},
    path::{Path, PathBuf},
};

use super::{Paths, Place};
use crate::status::Status;

#[derive(Clone, Copy, Debug)]
pub struct Here;

impl Paths for Here {
    fn home() -> Vec<u8> {
        let home = std::env::var_os("HOME").unwrap_or_default();
        home.as_bytes().to_vec()
    }

    fn place(parts: &[&[u8]]) -> Result<Place, Status> {
        let mut path = PathBuf::from("/");
        path.extend(parts.iter().map(|part| OsStr::from_bytes(part)));
        Ok(Place(path))
    }

    fn text(path: &Path) -> Vec<u8> {
        path.as_os_str().as_bytes().to_vec()
    }

    fn drives() -> Vec<PathBuf> {
        Vec::new()
    }

    fn link(target: &[u8], at: &Path) -> Result<(), Status> {
        Ok(symlink(OsStr::from_bytes(target), at)?)
    }
}
