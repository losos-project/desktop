//! Files on their way between the host and a machine.
//!
//! On the host, the relay runs this program as the person to read, write
//! or capture anything ([`read`], [`write`], [`screenshot`]), so the kernel
//! checks the person's own access, never root's ([`read`], [`write`],
//! [`remove`], [`screenshot`]). In a machine, `forward` keeps the copies it
//! was handed in [`Staging`] and writes each back to the host whenever an
//! app saves it; in a folder's copy, new files go back too, and removed
//! ones are removed.

mod replace;
mod staging;

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;
use std::process::{Command, Stdio};

pub use replace::write;
pub(crate) use replace::write_from;
pub use staging::Staging;

/// `losos-portal read PATH`: `file` or `dir` on a line, then the file's
/// bytes or a tar stream of the folder.
///
/// # Errors
/// If it is neither a folder nor a plain file, or cannot be read or sent.
pub fn read(path: &Path) -> io::Result<()> {
    let meta = fs::metadata(path)?;
    let mut out = io::stdout().lock();
    if meta.is_dir() {
        writeln!(out, "dir")?;
        out.flush()?;
        let status = Command::new("tar")
            .arg("-C")
            .arg(path)
            .args(["-cf", "-", "."])
            .stdin(Stdio::null())
            .status()?;
        return if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("tar failed"))
        };
    }
    let mut file = open_plain(path)?;
    writeln!(out, "file")?;
    io::copy(&mut file, &mut out)?;
    out.flush()
}

/// `path` opened for reading, when it is a regular file itself and not a
/// link to one: what was opened is checked against what the path names, so
/// a link put in its place cannot lead anywhere else.
fn open_plain(path: &Path) -> io::Result<File> {
    let file = File::open(path)?;
    let (opened, named) = (file.metadata()?, fs::symlink_metadata(path)?);
    if opened.is_file()
        && named.is_file()
        && (opened.dev(), opened.ino()) == (named.dev(), named.ino())
    {
        Ok(file)
    } else {
        Err(io::Error::other(format!(
            "{} is not a plain file",
            path.display()
        )))
    }
}

/// `losos-portal remove PATH`: a file, or a folder with everything in it,
/// that an app removed from its copy.
///
/// # Errors
/// If it is there and cannot be removed.
pub fn remove(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        // Gone already: what was asked for is so.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// `losos-portal screenshot`: the screen from the person's derisk
/// session, the way derisk's own portal asks for it, as for [`read`].
///
/// # Errors
/// If the session cannot be reached or gives no picture that can be read.
pub fn screenshot() -> io::Result<()> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set"))?;
    let socket = Path::new(&runtime).join("derisk/agent.sock");
    let mut stream = std::os::unix::net::UnixStream::connect(&socket)?;
    stream.write_all(b"{\"method\":\"screenshot\"}\n")?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    let reply: serde_json::Value =
        serde_json::from_str(&line).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if reply["ok"] != serde_json::Value::Bool(true) {
        return Err(io::Error::other(
            reply["error"]
                .as_str()
                .unwrap_or("the session refused")
                .to_owned(),
        ));
    }
    let path = reply["result"]["path"]
        .as_str()
        .ok_or_else(|| io::Error::other("the session returned no screenshot"))?;
    read(Path::new(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_files_and_folders() {
        let dir = std::env::temp_dir().join(format!("losos-portal-remove-{}", std::process::id()));
        fs::create_dir_all(dir.join("sub/deeper")).unwrap();
        fs::write(dir.join("sub/deeper/x"), "").unwrap();
        fs::write(dir.join("f"), "").unwrap();
        remove(&dir.join("f")).unwrap();
        remove(&dir.join("sub")).unwrap();
        // Gone already is done.
        remove(&dir.join("f")).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }
}
