//! What is in an archive, asked of bsdtar. It reads whatever somebody packed,
//! so it runs where it has the archive and no other file of the person's.

use std::{
    fs::File,
    io::{self, BufRead as _, BufReader, Read as _, Seek as _, SeekFrom},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use losos_package_kinds::{Holds, Kind};
use losos_words::t;

/// An archive, or the image of a disc.
#[derive(Debug)]
pub struct Archive<'a>(&'a File);

impl<'a> Archive<'a> {
    /// How long a list may take: one of a packed archive is at its end.
    const fn patience() -> Duration {
        Duration::from_secs(20)
    }

    /// More names than an archive with an installer has.
    const fn most() -> usize {
        200_000
    }

    /// What a file is, and what is in it if it is an archive.
    ///
    /// # Errors
    /// If the file cannot be read.
    pub fn kind(file: &File) -> io::Result<Kind> {
        let kind = Kind::of(file)?;
        if kind != Kind::Unknown || !Self::is_packed(file)? {
            return Ok(kind);
        }
        let names = Archive(file).names()?;
        Ok(Kind::archive(names.iter().map(String::as_str)))
    }

    pub const fn new(file: &'a File) -> Self {
        Self(file)
    }

    /// Whether it starts as an archive does: tar, or packed with gzip, bzip2,
    /// xz or zstd, or 7-Zip's and RAR's own.
    fn is_packed(mut file: &File) -> io::Result<bool> {
        let marks: [&[u8]; 6] = [
            b"\x1f\x8b",
            b"BZh",
            b"\xfd7zXZ\0",
            b"\x28\xb5\x2f\xfd",
            b"7z\xbc\xaf\x27\x1c",
            b"Rar!\x1a\x07",
        ];
        file.rewind()?;
        let mut head = Vec::new();
        file.take(512).read_to_end(&mut head)?;
        let is_tar = head
            .get(257..)
            .is_some_and(|rest| rest.starts_with(b"ustar"));
        Ok(is_tar || marks.iter().any(|mark| head.starts_with(mark)))
    }

    /// bsdtar with these words and the archive as its input. It may use the
    /// processor for as long as anybody waits, and no more memory than
    /// unpacking takes.
    fn ask(&self, words: &[&str], output: Stdio) -> io::Result<Child> {
        let mut input = self.0;
        input.seek(SeekFrom::Start(0))?;
        let read_only = ["/nix/store", "/usr", "/lib", "/lib64", "/bin"];
        let path = std::env::var("PATH").unwrap_or_default();
        Command::new("bwrap")
            .args(["--unshare-all", "--die-with-parent", "--new-session"])
            .args([
                "--cap-drop",
                "ALL",
                "--clearenv",
                "--setenv",
                "LANG",
                "C.UTF-8",
            ])
            .args(["--setenv", "PATH", &path])
            .args(read_only.iter().flat_map(|one| ["--ro-bind-try", one, one]))
            .args(["--dev", "/dev", "--", "bsdtar"])
            .args(words)
            .stdin(input.try_clone()?)
            .stdout(output)
            .stderr(Stdio::null())
            .spawn()
    }

    /// The names in it, as far as they are listed in time.
    fn names(&self) -> io::Result<Vec<String>> {
        let mut lister = self.ask(&["-tf", "-"], Stdio::piped())?;
        let (tell, told) = mpsc::channel();
        if let Some(list) = lister.stdout.take() {
            thread::spawn(move || {
                let lines = BufReader::new(list).lines().map_while(Result::ok);
                for line in lines.take(Self::most()) {
                    if tell.send(line).is_err() {
                        break;
                    }
                }
            });
        }
        let began = std::time::Instant::now();
        let mut names = Vec::new();
        while let Some(left) = Self::patience().checked_sub(began.elapsed()) {
            match told.recv_timeout(left) {
                Ok(name) => names.push(name),
                Err(_) => break,
            }
        }
        // It may have ended by itself.
        let _ = lister.kill();
        lister.wait()?;
        Ok(names)
    }

    /// Unpacks the one package for `holds` in it into `to`, and gives its
    /// name.
    ///
    /// # Errors
    /// If there is none, or it does not unpack.
    pub fn unpack(&self, holds: Holds, to: File) -> io::Result<String> {
        let names = self.names()?;
        let is_it = |name: &&String| Holds::archive([name.as_str()]) == holds;
        let missing = || io::Error::other(t!("there is no package in it"));
        let name = names.iter().find(is_it).ok_or_else(missing)?;
        // bsdtar takes these for a pattern.
        let mut exact = String::new();
        for letter in name.chars() {
            if "*?[]\\".contains(letter) {
                exact.push('\\');
            }
            exact.push(letter);
        }
        let ended = self.ask(&["-xOf", "-", "--", &exact], to.into())?.wait()?;
        if !ended.success() {
            return Err(io::Error::other(t!("it is broken")));
        }
        Ok(name.rsplit('/').next().unwrap_or(name).to_owned())
    }
}

#[cfg(test)]
mod tests;
