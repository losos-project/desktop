//! Files for the guest. `send` hands some over to be opened there, and
//! `watch` hands over each of the guest's packages that lands in a folder
//! here, such as the person's Downloads, so that a disk image a browser
//! fetched on this desktop opens in macOS as it would on a Mac.

mod downloads;

use std::fs::File;
use std::io::Read;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use app_windows_protocol::{self as protocol, FileData, FileRef, FileStart, Message};

use crate::link::{self, Link, Target};
use downloads::{look, Downloads};

/// What `watch` hands over when it is not told: macOS's disk images and
/// installer packages.
pub const MAC_PACKAGES: &[&str] = &["dmg", "pkg", "mpkg"];

/// How often `watch` looks at its folder. A download counts once its size
/// and time have stayed the same from one look to the next.
const LOOK_EVERY: Duration = Duration::from_secs(2);

/// Pieces waiting to be written before `send` reads more of the file.
const PIECES_AHEAD: usize = 8;

/// Hands files to a guest connected to, each opened there once whole when
/// `open` says so, and returns where the guest put them.
pub fn send(
    link: &Link,
    reader: &mut link::Reader,
    paths: &[PathBuf],
    open: bool,
) -> Result<Vec<String>, String> {
    send_with(link, reader, paths, open, |_, _| {})
}

/// [`send`], telling `saved` the number of each file in `paths` and where
/// the guest put it as soon as the guest has it, so that what was handed
/// over stays handed over when a later file fails.
pub fn send_with(
    link: &Link,
    reader: &mut link::Reader,
    paths: &[PathBuf],
    open: bool,
    mut saved_one: impl FnMut(usize, &str),
) -> Result<Vec<String>, String> {
    let mut saved = Vec::new();
    for (file, (n, path)) in (1..).zip(paths.iter().enumerate()) {
        send_one(link, file, path, open)?;
        loop {
            match protocol::read(reader).map_err(|e| format!("the guest hung up: {e}"))? {
                Message::FileSaved(s) if s.file == file => {
                    saved_one(n, &s.path);
                    saved.push(s.path);
                    break;
                }
                Message::Error(e) => return Err(format!("{}: {}", path.display(), e.message)),
                _ => {}
            }
        }
    }
    Ok(saved)
}

pub fn send_one(link: &Link, file: u32, path: &Path, open: bool) -> Result<(), String> {
    let mut input = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let meta = input
        .metadata()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    // What was opened must be the regular file the path names now, not a
    // link put there since it was looked at that leads somewhere else.
    let named = std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() || !named.is_file() || (meta.dev(), meta.ino()) != (named.dev(), named.ino())
    {
        return Err(format!(
            "{} is not the file that was looked at",
            path.display()
        ));
    }
    let size = meta.len();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| format!("{} is not a file", path.display()))?;
    link.send(Message::FileStart(FileStart {
        file,
        name,
        size,
        open,
    }));
    let mut sent = 0;
    while sent < size {
        while link.backlog() > PIECES_AHEAD {
            thread::sleep(Duration::from_millis(5));
        }
        let left = usize::try_from(size - sent).unwrap_or(usize::MAX);
        let mut piece = vec![0; protocol::FILE_PIECE.min(left)];
        input
            .read_exact(&mut piece)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        sent += piece.len() as u64;
        link.send(Message::FileData(FileData { file, data: piece }));
    }
    link.send(Message::FileEnd(FileRef { file }));
    Ok(())
}

/// Hands over every file with one of `extensions` that appears in `folder`
/// from now on, until killed. A guest that cannot be reached is tried
/// again at the next look, so a download made while it is off opens once
/// it is up.
pub fn watch(target: &Target, folder: &Path, extensions: &[String]) -> Result<(), String> {
    if !folder.is_dir() {
        return Err(format!("{} is not a folder", folder.display()));
    }
    let mut downloads = Downloads::new(look(folder, extensions));
    eprintln!(
        "app-windows: handing {} from {} to the guest",
        extensions.join(", "),
        folder.display()
    );
    loop {
        thread::sleep(LOOK_EVERY);
        let ready = downloads.settled(look(folder, extensions));
        if ready.is_empty() {
            continue;
        }
        // Each file counts as handed over the moment the guest has it, so
        // a later one failing does not make it open again.
        let sent = link::connect(target).and_then(|(_, link, mut reader)| {
            send_with(&link, &mut reader, &ready, true, |n, there| {
                eprintln!("app-windows: {} opened as {there}", ready[n].display());
                downloads.sent(&ready[n..=n]);
            })
        });
        if let Err(e) = sent {
            eprintln!("app-windows: {e}; trying again");
        }
    }
}
