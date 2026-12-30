use std::io;
use std::num::NonZeroU64;

use crate::frame::Message;
use crate::kind::Kind;
use crate::parts::{Body, Parts};

/// What memory is for, as the renderer takes the two in differently.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Use {
    /// Commands and answers, which the renderer itself reads and writes.
    Commands = 1,
    /// Buffers and pictures, which the card reads and writes.
    Card = 2,
}

impl Use {
    pub(crate) fn read(parts: &mut Parts) -> io::Result<Self> {
        match parts.u32()? {
            1 => Ok(Self::Commands),
            2 => Ok(Self::Card),
            other => {
                let text = format!("memory has no use {other}");
                Err(io::Error::new(io::ErrorKind::InvalidData, text))
            }
        }
    }
}

/// Where memory lies in a section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place {
    section: u32,
    offset: u64,
    size: u64,
}

impl Place {
    #[must_use]
    pub const fn new(section: u32, offset: u64, size: u64) -> Self {
        Self {
            section,
            offset,
            size,
        }
    }

    #[must_use]
    pub const fn section(&self) -> u32 {
        self.section
    }

    #[must_use]
    pub const fn offset(&self) -> u64 {
        self.offset
    }

    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }
}

/// Commands for the renderer, and the number that it says they are done with.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Submission {
    ring: u32,
    /// 0 asks for no answer.
    fence: u64,
    commands: Vec<u8>,
}

impl Submission {
    #[must_use]
    pub const fn new(ring: u32, fence: Option<NonZeroU64>, commands: Vec<u8>) -> Self {
        let fence = match fence {
            Some(fence) => fence.get(),
            None => 0,
        };
        Self {
            ring,
            fence,
            commands,
        }
    }

    #[must_use]
    pub const fn ring(&self) -> u32 {
        self.ring
    }

    /// The number of the answer, if one is wanted.
    #[must_use]
    pub const fn fence(&self) -> Option<NonZeroU64> {
        NonZeroU64::new(self.fence)
    }

    #[must_use]
    pub fn commands(&self) -> &[u8] {
        &self.commands
    }

    pub(crate) fn write(&self, body: &mut Vec<u8>) {
        Body::new(body)
            .u32(self.ring)
            .u32(0)
            .u64(self.fence)
            .bytes(&self.commands);
    }

    pub(crate) fn read(mut parts: Parts) -> io::Result<Self> {
        let ring = parts.u32()?;
        parts.pad()?;
        Ok(Self {
            ring,
            fence: parts.u64()?,
            commands: parts.rest().to_vec(),
        })
    }
}

/// What a program's driver asks windows-card-server for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Ask {
    /// The card, for the program of this name.
    Open(String),
    /// Memory, which the answer gives a number.
    Allocate {
        usage: Use,
        size: u64,
    },
    Free {
        resource: u32,
    },
    Submit(Submission),
}

impl Message for Ask {
    fn kind(&self) -> Kind {
        match self {
            Self::Open(_) => Kind::Open,
            Self::Allocate { .. } => Kind::Allocate,
            Self::Free { .. } => Kind::Free,
            Self::Submit(_) => Kind::Submit,
        }
    }

    fn write(&self, body: &mut Vec<u8>) {
        match self {
            Self::Open(name) => body.extend_from_slice(name.as_bytes()),
            Self::Allocate { usage, size } => {
                Body::new(body).u32(*usage as u32).u32(0).u64(*size);
            }
            Self::Free { resource } => {
                Body::new(body).u32(*resource);
            }
            Self::Submit(submission) => submission.write(body),
        }
    }

    fn read(kind: Kind, body: &[u8]) -> io::Result<Self> {
        let mut parts = Parts::new(body);
        match kind {
            Kind::Open => Ok(Self::Open(String::from_utf8_lossy(body).into_owned())),
            Kind::Allocate => {
                let usage = Use::read(&mut parts)?;
                parts.pad()?;
                let size = parts.u64()?;
                Ok(Self::Allocate { usage, size })
            }
            Kind::Free => Ok(Self::Free {
                resource: parts.u32()?,
            }),
            Kind::Submit => Submission::read(parts).map(Self::Submit),
            other => Err(Self::wrong(other)),
        }
    }
}
