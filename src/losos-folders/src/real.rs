//! A file or folder of the person's, held open by its inode. Every step from
//! it is one name in the folder it is, and never through a link: the app may
//! swap any name for a link at any time.

use std::ffi::OsStr;
use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use fuser::{Errno, FileAttr, FileType, INodeNo, OpenFlags, RenameFlags};
use rustix::fs::{self, AtFlags, Mode, OFlags, RenameFlags as Rename, ResolveFlags, CWD};

mod change;

/// What fails, as the app is told.
pub type Outcome<T> = Result<T, Errno>;

#[derive(Clone)]
pub struct Real(Arc<OwnedFd>);

impl Real {
    /// The folder at `path`, which is where it really is: a link on the way
    /// was put there since.
    pub fn open(path: &Path) -> Outcome<Self> {
        let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let within = ResolveFlags::NO_SYMLINKS;
        let fd = fs::openat2(CWD, path, flags, Mode::empty(), within).map_err(Self::errno)?;
        Ok(Self(Arc::new(fd)))
    }

    /// The file that is open as `file`.
    pub fn of(file: &File) -> Outcome<Self> {
        let path = format!("/proc/self/fd/{}", file.as_raw_fd());
        let fd = fs::open(path, OFlags::PATH | OFlags::CLOEXEC, Mode::empty());
        Ok(Self(Arc::new(fd.map_err(Self::errno)?)))
    }

    pub fn errno(error: rustix::io::Errno) -> Errno {
        Errno::from_i32(error.raw_os_error())
    }

    /// The inode itself, as a path that is open to every call.
    fn path(&self) -> PathBuf {
        PathBuf::from(format!("/proc/self/fd/{}", self.0.as_raw_fd()))
    }

    /// `name`, if it is one name and neither this folder nor the one above.
    fn plain(name: &OsStr) -> Outcome<&OsStr> {
        let one = !name.as_encoded_bytes().contains(&b'/');
        let real = !matches!(name.as_encoded_bytes(), b"" | b"." | b"..");
        if one && real {
            Ok(name)
        } else {
            Err(Errno::EINVAL)
        }
    }

    pub fn child(&self, name: &OsStr) -> Outcome<Self> {
        let flags = OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let within = ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS;
        fs::openat2(&*self.0, Self::plain(name)?, flags, Mode::empty(), within)
            .map(|fd| Self(Arc::new(fd)))
            .map_err(Self::errno)
    }

    /// The device and the inode, which stay this file's while it is held.
    pub fn identity(&self) -> Outcome<(u64, u64)> {
        let stat = fs::fstat(&*self.0).map_err(Self::errno)?;
        Ok((stat.st_dev, stat.st_ino))
    }

    /// The attributes, under the number `ino` the kernel knows the file by.
    pub fn attr(&self, ino: u64) -> Outcome<FileAttr> {
        let stat = fs::fstat(&*self.0).map_err(Self::errno)?;
        let time = |seconds: i64, more: u64| {
            let seconds = u64::try_from(seconds).unwrap_or_default();
            SystemTime::UNIX_EPOCH + Duration::from_secs(seconds) + Duration::from_nanos(more)
        };
        Ok(FileAttr {
            ino: INodeNo(ino),
            size: u64::try_from(stat.st_size).unwrap_or_default(),
            blocks: u64::try_from(stat.st_blocks).unwrap_or_default(),
            atime: time(stat.st_atime, stat.st_atime_nsec),
            mtime: time(stat.st_mtime, stat.st_mtime_nsec),
            ctime: time(stat.st_ctime, stat.st_ctime_nsec),
            crtime: SystemTime::UNIX_EPOCH,
            kind: Self::kind(fs::FileType::from_raw_mode(stat.st_mode)),
            perm: u16::try_from(stat.st_mode & 0o7777).unwrap_or_default(),
            nlink: u32::try_from(stat.st_nlink).unwrap_or(u32::MAX),
            uid: stat.st_uid,
            gid: stat.st_gid,
            rdev: 0,
            blksize: 4096,
            flags: 0,
        })
    }

    pub fn kind(kind: fs::FileType) -> FileType {
        match kind {
            fs::FileType::Directory => FileType::Directory,
            fs::FileType::Symlink => FileType::Symlink,
            fs::FileType::Fifo => FileType::NamedPipe,
            fs::FileType::Socket => FileType::Socket,
            fs::FileType::CharacterDevice => FileType::CharDevice,
            fs::FileType::BlockDevice => FileType::BlockDevice,
            _ => FileType::RegularFile,
        }
    }

    /// Opens the file for reading or writing, or the folder for its names.
    pub fn open_as(&self, flags: OpenFlags) -> Outcome<File> {
        let made = OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW;
        let flags = Self::flags(flags) - made;
        fs::open(self.path(), flags | OFlags::CLOEXEC, Mode::empty())
            .map(File::from)
            .map_err(Self::errno)
    }

    /// What the app asked for, without `O_DIRECT`: its reads and writes come
    /// here in pieces that are not aligned.
    fn flags(flags: OpenFlags) -> OFlags {
        OFlags::from_bits_retain(flags.0.cast_unsigned()) - OFlags::DIRECT
    }

    /// The permissions an app may set: never to run as the file's owner.
    fn mode(bits: u16) -> Mode {
        Mode::from_raw_mode(u32::from(bits) & 0o1777)
    }

    /// Makes the file `name` and opens it.
    pub fn create(&self, name: &OsStr, bits: u16, flags: OpenFlags) -> Outcome<File> {
        let flags = Self::flags(flags) | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let within = ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS;
        fs::openat2(
            &*self.0,
            Self::plain(name)?,
            flags,
            Self::mode(bits),
            within,
        )
        .map(File::from)
        .map_err(Self::errno)
    }

    pub fn make_folder(&self, name: &OsStr, bits: u16) -> Outcome<()> {
        fs::mkdirat(&*self.0, Self::plain(name)?, Self::mode(bits)).map_err(Self::errno)
    }

    pub fn make_link(&self, name: &OsStr, target: &Path) -> Outcome<()> {
        fs::symlinkat(target, &*self.0, Self::plain(name)?).map_err(Self::errno)
    }

    pub fn remove(&self, name: &OsStr, folder: bool) -> Outcome<()> {
        let flags = if folder {
            AtFlags::REMOVEDIR
        } else {
            AtFlags::empty()
        };
        fs::unlinkat(&*self.0, Self::plain(name)?, flags).map_err(Self::errno)
    }

    pub fn rename(&self, from: &OsStr, at: &Self, to: &OsStr, how: RenameFlags) -> Outcome<()> {
        let how = Rename::from_bits_retain(how.bits()) & (Rename::NOREPLACE | Rename::EXCHANGE);
        let (from, to) = (Self::plain(from)?, Self::plain(to)?);
        fs::renameat_with(&*self.0, from, &*at.0, to, how).map_err(Self::errno)
    }

    /// Where a link leads. The kernel follows it as the app would.
    pub fn target(&self) -> Outcome<Vec<u8>> {
        fs::readlinkat(&*self.0, "", Vec::new())
            .map(std::ffi::CString::into_bytes)
            .map_err(Self::errno)
    }

    pub fn space(&self) -> Outcome<fs::StatVfs> {
        fs::fstatvfs(&*self.0).map_err(Self::errno)
    }
}
