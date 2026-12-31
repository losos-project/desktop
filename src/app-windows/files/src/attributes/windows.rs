//! What Windows has of owners and permissions: a file can be read-only.

use std::{
    fs::{self, File, Metadata},
    io,
    os::windows::fs::OpenOptionsExt as _,
    path::Path,
};

use super::Files;

#[derive(Clone, Copy, Debug)]
pub struct Here;

/// What a file is opened for.
#[derive(Clone, Copy, Debug)]
#[repr(u32)]
enum Access {
    WriteAttributes = 0x100,
    /// Folders are opened only with this flag.
    Folders = 0x0200_0000,
}

impl Files for Here {
    fn owner(_: &Metadata) -> Option<(u32, u32)> {
        None
    }

    fn set_owner(_: &Path, _: (u32, u32)) -> io::Result<()> {
        Ok(())
    }

    fn mode(file: &Metadata) -> u32 {
        let kind = file.file_type();
        let writing = if file.permissions().readonly() {
            0
        } else {
            0o200
        };
        match () {
            () if kind.is_symlink() => 0o120_777,
            () if kind.is_dir() => 0o040_755,
            () => 0o100_444 | writing,
        }
    }

    fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
        let mut permissions = fs::metadata(path)?.permissions();
        permissions.set_readonly(mode & 0o200 == 0);
        fs::set_permissions(path, permissions)
    }

    fn for_times(path: &Path) -> io::Result<File> {
        let mut how = File::options();
        how.access_mode(Access::WriteAttributes as u32);
        how.custom_flags(Access::Folders as u32).open(path)
    }
}
