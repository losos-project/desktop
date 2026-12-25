//! The files a machine was handed, kept where its apps can use them.

mod watch;
mod write_back;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use self::watch::Watch;
use crate::{read_json, receive_stream, safe_name, write_json, Reply, Request};

/// Where a machine keeps the files it was handed, and writes them back
/// from: `$XDG_DATA_HOME/losos-portal/<n>/<name>`, one folder each, which
/// the frontend hands the app (through the document portal, for a
/// Flatpak). An index there remembers which host file or folder each one
/// is, so saving keeps working after `forward` starts again.
pub struct Staging {
    root: PathBuf,
    inotify: OwnedFd,
    watches: Mutex<HashMap<i32, Watch>>,
    next: AtomicU64,
}

/// One file or folder handed to the machine.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Copy {
    local: PathBuf,
    host: PathBuf,
}

impl Copy {
    fn child(&self, name: &std::ffi::OsStr) -> Copy {
        Copy {
            local: self.local.join(name),
            host: self.host.join(name),
        }
    }
}

impl Staging {
    /// The person's own, with every copy in its index watched again.
    ///
    /// # Errors
    /// If there is no home to keep files in, or its folder cannot be made or watched.
    pub fn open() -> io::Result<Staging> {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .ok_or_else(|| io::Error::other("HOME is not set"))?;
        let staging = Staging::at(data.join("losos-portal"))?;
        for line in fs::read_to_string(staging.index())
            .unwrap_or_default()
            .lines()
        {
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                [local, host] => {
                    let copy = Copy {
                        local: local.into(),
                        host: host.into(),
                    };
                    if copy.local.parent().is_some_and(Path::exists) {
                        let _ = staging.watch(copy);
                    }
                }
                ["tree", local, host] => {
                    let copy = Copy {
                        local: local.into(),
                        host: host.into(),
                    };
                    if copy.local.is_dir() {
                        let _ = staging.watch_tree(&copy);
                    }
                }
                _ => {}
            }
        }
        Ok(staging)
    }

    /// The files kept in `root`.
    pub(crate) fn at(root: PathBuf) -> io::Result<Staging> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root)?;
        // SAFETY: a plain syscall; the fd is owned at once.
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Staging {
            root,
            // SAFETY: fd is fresh and nothing else owns it.
            inotify: unsafe { OwnedFd::from_raw_fd(fd) },
            watches: Mutex::new(HashMap::new()),
            next: AtomicU64::new(0),
        })
    }

    fn index(&self) -> PathBuf {
        self.root.join("index")
    }

    /// A new folder for one file.
    fn folder(&self) -> io::Result<PathBuf> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let dir = self.root.join(format!(
            "{now}-{}",
            self.next.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        Ok(dir)
    }

    /// The local copy of `host`, written back whenever it changes, and fetched
    /// through `connect` when `fetch` (a file opened, not one about to be saved).
    ///
    /// # Errors
    /// If the relay refuses or cannot be reached, or the copy cannot be made or watched.
    pub fn place<S: Read + Write>(
        &self,
        host: &Path,
        fetch: bool,
        connect: impl Fn() -> io::Result<S>,
    ) -> io::Result<PathBuf> {
        let name = safe_name(&host.file_name().unwrap_or_default().to_string_lossy());
        let local = self.folder()?.join(name);
        let mut folder = false;
        if fetch {
            let mut relay = connect()?;
            write_json(
                &mut relay,
                &Request::Fetch {
                    path: host.to_string_lossy().into_owned(),
                },
            )?;
            let reply: Reply = read_json(&mut relay)?;
            if !reply.ok {
                return Err(io::Error::other(reply.message.unwrap_or_default()));
            }
            if reply.kind.as_deref() == Some("dir") {
                folder = true;
                fs::create_dir(&local)?;
                let mut tar = Command::new("tar")
                    .arg("-C")
                    .arg(&local)
                    .args(["--no-same-owner", "-xf", "-"])
                    .stdin(Stdio::piped())
                    .spawn()?;
                let input = tar.stdin.take();
                let mut input = input.ok_or_else(|| io::Error::other("tar takes no input"))?;
                receive_stream(&mut relay, &mut input)?;
                drop(input);
                if !tar.wait()?.success() {
                    return Err(io::Error::other("cannot unpack the folder"));
                }
            } else {
                let mut file = File::create(&local)?;
                receive_stream(&mut relay, &mut file)?;
                file.sync_all()?;
            }
        }
        let copy = Copy {
            local: local.clone(),
            host: host.to_owned(),
        };
        let mut index = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.index())?;
        if folder {
            self.watch_tree(&copy)?;
            writeln!(
                index,
                "tree\t{}\t{}",
                copy.local.display(),
                copy.host.display()
            )?;
        } else {
            self.watch(copy.clone())?;
            writeln!(index, "{}\t{}", copy.local.display(), copy.host.display())?;
        }
        Ok(local)
    }
}
