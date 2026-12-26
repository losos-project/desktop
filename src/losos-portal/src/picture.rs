//! The wallpaper's picture, which an app names by its path and the portal
//! machine can read only as a copy the relay makes of it.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use nix::fcntl::OFlag;

use crate::files::write_from;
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
    #[must_use]
    pub fn uploads(home: &Path, machine: &str) -> PathBuf {
        home.join(".cache/losos-portal/uploads")
            .join(safe_name(machine))
    }

    /// `losos-portal upload`, the relay's helper: `input` as the only
    /// picture kept from `machine`, since nobody needs the ones before it.
    ///
    /// # Errors
    /// If it is over the limit, or cannot be read or kept.
    pub fn receive(
        home: &Path,
        machine: &str,
        name: &str,
        input: &mut impl Read,
    ) -> io::Result<()> {
        let uploads = Self::uploads(home, machine);
        match std::fs::remove_dir_all(&uploads) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let left = Self::MOST;
        write_from(&uploads.join(safe_name(name)), &mut AtMost { input, left })
    }

    /// Opens the picture at `path` without waiting for anyone.
    ///
    /// # Errors
    /// If it cannot be opened, or what was opened, whatever its path says, is a
    /// pipe, a device or anything else but a file of a sensible size.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags((OFlag::O_NONBLOCK | OFlag::O_NOCTTY).bits())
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
    ///
    /// # Errors
    /// If the relay cannot be reached or does not take it.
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

/// Reads `input`, and fails once it gives more than what is `left`: what
/// was cut off is no picture.
struct AtMost<'a, R> {
    input: &'a mut R,
    left: u64,
}

impl<R: Read> Read for AtMost<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let got = self.input.read(buf)?;
        self.left = self
            .left
            .checked_sub(got as u64)
            .ok_or_else(|| io::Error::other("more than a picture takes"))?;
        Ok(got)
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

    #[test]
    fn only_the_last_picture_of_a_machine_is_kept() {
        let home = std::env::temp_dir().join(format!("losos-portal-upload-{}", std::process::id()));
        let kept = |machine: &str| -> Vec<_> {
            std::fs::read_dir(Picture::uploads(&home, machine))
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect()
        };
        for (machine, name) in [("other", "sea.png"), ("work", "a.png"), ("work", "b.png")] {
            Picture::receive(&home, machine, name, &mut &b"png"[..]).unwrap();
        }
        assert_eq!(kept("work"), ["b.png"]);
        assert_eq!(kept("other"), ["sea.png"]);
        // One without end leaves nothing, not even a part of it.
        assert!(Picture::receive(&home, "work", "c.png", &mut io::repeat(0)).is_err());
        assert_eq!(kept("work"), [""; 0]);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
