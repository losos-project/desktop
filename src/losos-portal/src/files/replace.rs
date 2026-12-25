//! Writing a file whole or not at all: beside it first, then over it.

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt as _, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// `losos-portal write PATH`: standard input into `PATH`, whole or not at
/// all: into a file beside it, then renamed over it, keeping its mode.
///
/// # Errors
/// If it cannot be written; what was at `PATH` is then as it was.
pub fn write(path: &Path) -> io::Result<()> {
    write_from(path, &mut io::stdin().lock())
}

pub(crate) fn write_from(path: &Path, input: &mut impl Read) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("no folder to write in"))?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("no file name"))?;
    let mut prefix = std::ffi::OsString::from(".");
    prefix.push(name);
    prefix.push(".losos-portal-");
    sweep(parent, &prefix);
    let mode = fs::metadata(path).map_or(0o644, |m| m.permissions().mode());
    let (mut file, temp) = temp_file(parent, &prefix)?;
    let result = (|| {
        io::copy(input, &mut file)?;
        file.set_permissions(fs::Permissions::from_mode(mode & 0o7777))?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// A new file in `parent` named from `prefix`, which did not exist: made
/// with `O_EXCL`, so a link left there is never written through, and for
/// the person alone until it is renamed.
fn temp_file(parent: &Path, prefix: &std::ffi::OsStr) -> io::Result<(File, PathBuf)> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut last = io::Error::other("no temporary file");
    for _ in 0..16 {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let mut name = prefix.to_os_string();
        name.push(format!(
            "{}-{unique:x}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let temp = parent.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
        {
            Ok(file) => return Ok((file, temp)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Takes away what writes into `parent` that began with `prefix` and never
/// finished, an hour on: a transfer that was cut leaves its file behind.
fn sweep(parent: &Path, prefix: &std::ffi::OsStr) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > Duration::from_hours(1));
        if old
            && entry.file_name().as_bytes().starts_with(prefix.as_bytes())
            && entry.file_type().is_ok_and(|t| t.is_file())
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_whole_files_keeping_the_mode() {
        let dir = std::env::temp_dir().join(format!("losos-portal-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.txt");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        write_from(&path, &mut &b"new"[..]).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // Nothing left beside it.
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        // A new file in a new folder, as an upload is.
        let upload = dir.join("uploads/work/p.png");
        write_from(&upload, &mut &b"png"[..]).unwrap();
        assert_eq!(fs::read(&upload).unwrap(), b"png");
        fs::remove_dir_all(&dir).unwrap();
    }
}
