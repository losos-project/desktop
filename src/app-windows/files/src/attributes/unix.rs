//! Owners and permissions as Linux, Android and macOS have them.

use std::{
    fs::{self, File, Metadata, Permissions},
    io,
    os::unix::fs::{MetadataExt as _, PermissionsExt as _, chown},
    path::Path,
};

use super::Files;

#[derive(Clone, Copy, Debug)]
pub struct Here;

impl Files for Here {
    fn owner(file: &Metadata) -> Option<(u32, u32)> {
        Some((file.uid(), file.gid()))
    }

    fn set_owner(path: &Path, (user, group): (u32, u32)) -> io::Result<()> {
        chown(path, Some(user), Some(group))
    }

    fn mode(file: &Metadata) -> u32 {
        file.mode()
    }

    /// Without the bits that lend a program its owner's rights.
    fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
        fs::set_permissions(path, Permissions::from_mode(mode & 0o1777))
    }

    /// Its owner may, even without writing it.
    fn for_times(path: &Path) -> io::Result<File> {
        File::open(path)
    }
}
