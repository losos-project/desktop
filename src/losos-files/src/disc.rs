//! The image of a disc, such as an `.iso`: a person's own file, which the
//! files machine reads as it does a disc.

mod drawer;

use std::fs::File;
use std::io::{IoSlice, Read as _};
use std::mem::MaybeUninit;
use std::os::fd::AsFd as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use losos_package_kinds::Kind;
use miette::{miette, IntoDiagnostic, Result, WrapErr};
use rustix::net::{sendmsg, SendAncillaryBuffer, SendAncillaryMessage, SendFlags};

use crate::Folder;

pub use drawer::Drawer;

/// The image of a disc, opened by the person whose it is.
#[derive(Debug)]
pub struct Disc(File);

impl Disc {
    /// The one at `path`.
    ///
    /// # Errors
    /// The person cannot read it, or it is something else.
    pub fn of(path: &Path) -> Result<Self> {
        let read = File::open(path).and_then(|file| Ok((Kind::of(&file)?, file)));
        let (kind, file) = read
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot read {}", path.display()))?;
        match kind {
            Kind::Disc(_) => Ok(Self(file)),
            _ => Err(miette!("{} is not the image of a disc", path.display())),
        }
    }

    /// Hands it to root's half as it is open here, so that nobody has a disc
    /// opened that they cannot read, and gives the folder it is at.
    ///
    /// # Errors
    /// The machine does not take it, or cannot read it.
    pub fn open(&self) -> Result<PathBuf> {
        let mut socket = UnixStream::connect("/run/losos-files-disc.sock")
            .into_diagnostic()
            .wrap_err("cannot ask for a disc to be opened")?;
        let (files, mut space) = (
            [self.0.as_fd()],
            [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))],
        );
        let mut with = SendAncillaryBuffer::new(&mut space);
        with.push(SendAncillaryMessage::ScmRights(&files));
        sendmsg(
            &socket,
            &[IoSlice::new(b"\n")],
            &mut with,
            SendFlags::empty(),
        )
        .into_diagnostic()?;
        let mut said = String::new();
        socket.read_to_string(&mut said).into_diagnostic()?;
        let answer: Result<String, String> = serde_json::from_str(&said)
            .into_diagnostic()
            .wrap_err("the disc could not be opened")?;
        Folder::of(&answer.map_err(|why| miette!("{why}"))?)?.wait()
    }
}
