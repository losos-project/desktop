//! Handing open files to the unit's next command: systemd keeps them, and
//! passes them on.

use std::{
    env, fs,
    io::{IoSlice, Read, Write},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        linux::net::SocketAddrExt,
        unix::{
            fs::FileTypeExt,
            net::{SocketAddr, UnixDatagram, UnixStream},
        },
    },
    path::{Component, Path},
    thread,
    time::{Duration, Instant},
};

use rustix::{
    fs::{CWD, MemfdFlags, Mode, OFlags, ResolveFlags, memfd_create, openat2},
    io::Errno,
    net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg},
    pipe::pipe,
};

use crate::{
    Error, Result,
    arguments::{Access, Handed},
};

/// The unit's line to systemd.
pub struct Notify(UnixDatagram);

impl Notify {
    /// The line, which a unit with `NotifyAccess=all` has.
    ///
    /// # Errors
    /// This is no such unit.
    pub fn open() -> Result<Notify> {
        let path = env::var("NOTIFY_SOCKET")
            .map_err(|_| Error::Program("only a unit can start a machine".to_owned()))?;
        let address = match path.strip_prefix('@') {
            Some(name) => SocketAddr::from_abstract_name(name),
            None => SocketAddr::from_pathname(&path),
        }
        .map_err(Error::file(&path))?;
        let socket = UnixDatagram::unbound().map_err(Error::file(&path))?;
        socket.connect_addr(&address).map_err(Error::file(&path))?;
        Ok(Notify(socket))
    }

    /// Hands over every one of `files`, and waits until systemd has them.
    ///
    /// # Errors
    /// One could not be opened.
    pub fn hand_over(&self, files: &[Handed]) -> Result<()> {
        for file in files {
            let open = Notify::file(file)?;
            // FDPOLL: systemd would drop a file that says something happened
            // to it.
            let message = format!("FDSTORE=1\nFDPOLL=0\nFDNAME={}", file.name());
            self.send(&message, open.as_fd())?;
        }
        let (mut wait, ready) = pipe()
            .map(|(wait, ready)| (fs::File::from(wait), ready))
            .map_err(|error| Error::File("a pipe".to_owned(), error.into()))?;
        self.send("BARRIER=1", ready.as_fd())?;
        drop(ready);
        // systemd closes its end once it has read all before.
        wait.read_to_end(&mut Vec::new())
            .map_err(Error::file("systemd"))?;
        Ok(())
    }

    fn send(&self, message: &str, file: BorrowedFd) -> Result<()> {
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut control = SendAncillaryBuffer::new(&mut space);
        let files = [file];
        control.push(SendAncillaryMessage::ScmRights(&files));
        sendmsg(
            &self.0,
            &[IoSlice::new(message.as_bytes())],
            &mut control,
            SendFlags::NOSIGNAL,
        )
        .map_err(|error| Error::File("systemd".to_owned(), error.into()))?;
        Ok(())
    }

    fn file(handed: &Handed) -> Result<OwnedFd> {
        let path = Path::new(handed.path());
        let what = || Error::file(path.display());
        match handed.access() {
            Access::Socket => {
                // What listens there may have started only just now.
                let end = Instant::now() + Duration::from_secs(20);
                loop {
                    match UnixStream::connect(path) {
                        Err(_) if Instant::now() < end => {
                            thread::sleep(Duration::from_millis(50));
                        }
                        connected => return Ok(connected.map_err(what())?.into()),
                    }
                }
            }
            Access::Secret => {
                let key = fs::read(path).map_err(what())?;
                let memory = memfd_create("key", MemfdFlags::CLOEXEC)
                    .map_err(|error| Error::File("a key".to_owned(), error.into()))?;
                let mut memory = fs::File::from(memory);
                memory.write_all(&key).map_err(what())?;
                Ok(memory.into())
            }
            Access::Folder => Ok(Notify::plain(path, OFlags::RDONLY | OFlags::DIRECTORY)?.into()),
            Access::Read => Notify::disk(path, OFlags::RDONLY),
            Access::Write => Notify::disk(path, OFlags::RDWR),
            Access::Direct => Notify::disk(path, OFlags::RDWR | OFlags::DIRECT),
        }
    }

    fn disk(path: &Path, how: OFlags) -> Result<OwnedFd> {
        // A pipe in a file's place would wait for ever.
        let file = Notify::plain(path, how | OFlags::NONBLOCK | OFlags::NOCTTY)?;
        let kind = file.metadata().map_err(Error::file(path.display()))?;
        let kind = kind.file_type();
        if kind.is_file() || kind.is_block_device() || kind.is_char_device() {
            Ok(file.into())
        } else {
            Err(Error::Conflict(format!(
                "{} is no file or device",
                path.display()
            )))
        }
    }

    /// Opens `path`, following no link: whoever was let give a machine a file
    /// of theirs could put a link in its place, and have root open another.
    /// Only the links to devices are root's own.
    fn plain(path: &Path, how: OFlags) -> Result<fs::File> {
        let device = path.starts_with("/dev")
            && !path.starts_with("/dev/shm")
            && !path.components().any(|part| part == Component::ParentDir);
        let resolve = if device {
            ResolveFlags::empty()
        } else {
            ResolveFlags::NO_SYMLINKS
        };
        match openat2(CWD, path, how | OFlags::CLOEXEC, Mode::empty(), resolve) {
            Ok(file) => Ok(file.into()),
            Err(Errno::LOOP) => Err(Error::Conflict(format!(
                "{} is, or goes through, a link to somewhere else",
                path.display()
            ))),
            Err(error) => Err(Error::File(path.display().to_string(), error.into())),
        }
    }
}
