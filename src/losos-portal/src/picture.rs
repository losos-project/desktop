//! The wallpaper's picture, which an app names by its path and the portal
//! machine can read only as a copy the relay makes of it.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::forward::{Place, Relay};
use crate::{read_json, safe_name, send_stream, write_json, Reply, Request};

/// A picture opened to be copied, and how much of it there is.
#[derive(Debug)]
pub struct Picture {
    name: String,
    file: File,
    size: u64,
}

impl Picture {
    /// More than any picture for a screen takes: 256 MiB.
    const MOST: u64 = 256 << 20;

    /// Where the relay keeps what `machine` sent it, in the person's home.
    pub fn uploads(home: &Path, machine: &str) -> PathBuf {
        home.join(".cache/losos-portal/uploads")
            .join(safe_name(machine))
    }

    /// Opens the picture at `path` without waiting for anyone: a pipe, a
    /// device or anything else that is not a file of a sensible size is
    /// refused, by what was opened and not by what the path names.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
            .open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > Self::MOST {
            return Err(io::Error::other(format!(
                "{} is not a picture file of at most {} MiB",
                path.display(),
                Self::MOST >> 20
            )));
        }
        Ok(Picture {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            file,
            size: meta.len(),
        })
    }

    /// The relay's copy of it, where the portal machine can read it.
    pub fn upload(self, place: Place) -> io::Result<PathBuf> {
        let mut relay = Relay::connect(place)?;
        write_json(&mut relay, &Request::Upload { name: self.name })?;
        send_stream(&mut relay, &mut self.file.take(self.size))?;
        let reply: Reply = read_json(&mut relay)?;
        match reply.path {
            Some(path) if reply.ok => Ok(path.into()),
            _ => Err(io::Error::other(reply.message.unwrap_or_default())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_of_a_sensible_size_is_a_picture() {
        let dir = std::env::temp_dir().join(format!("losos-portal-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let picture = dir.join("sky.png");
        std::fs::write(&picture, "png").unwrap();
        assert_eq!(Picture::open(&picture).unwrap().size, 3);
        // Nobody writes to it, and still nothing waits for them.
        let pipe = dir.join("pipe.png");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        assert!(Picture::open(&pipe).is_err());
        assert!(Picture::open(&dir).is_err());
        let huge = dir.join("huge.png");
        File::create(&huge)
            .unwrap()
            .set_len(Picture::MOST + 1)
            .unwrap();
        assert!(Picture::open(&huge).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
