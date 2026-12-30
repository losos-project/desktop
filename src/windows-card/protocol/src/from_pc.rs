use std::io;

use crate::frame::Message;
use crate::kind::Kind;
use crate::parts::{Body, Parts};

/// What the PC tells windows-card-server.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FromPc {
    /// The PC knows of no program or section: it did as it was told in the
    /// `Hello` of this number, or with 0 it has just started.
    Hello {
        number: u32,
    },
    /// As [`crate::Answer::Opened`].
    Opened {
        program: u32,
        rings: u32,
        abilities: Vec<u8>,
    },
    /// Whether the PC found all pages of a section.
    Placed {
        section: u32,
        found: bool,
    },
    /// Neither the renderer nor the card has that memory any more.
    Freed {
        program: u32,
        resource: u32,
    },
    Retired {
        program: u32,
        ring: u32,
        fence: u64,
    },
    /// The renderer gave the program up.
    Lost {
        program: u32,
    },
}

impl Message for FromPc {
    fn kind(&self) -> Kind {
        match self {
            Self::Hello { .. } => Kind::Hello,
            Self::Opened { .. } => Kind::Opened,
            Self::Placed { .. } => Kind::Placed,
            Self::Freed { .. } => Kind::Freed,
            Self::Retired { .. } => Kind::Retired,
            Self::Lost { .. } => Kind::Lost,
        }
    }

    fn write(&self, body: &mut Vec<u8>) {
        match self {
            Self::Hello { number } => Body::new(body).u32(*number),
            Self::Opened {
                program,
                rings,
                abilities,
            } => Body::new(body).u32(*program).u32(*rings).bytes(abilities),
            Self::Placed { section, found } => Body::new(body).u32(*section).u32(u32::from(*found)),
            Self::Freed { program, resource } => Body::new(body).u32(*program).u32(*resource),
            Self::Retired {
                program,
                ring,
                fence,
            } => Body::new(body).u32(*program).u32(*ring).u64(*fence),
            Self::Lost { program } => Body::new(body).u32(*program),
        };
    }

    fn read(kind: Kind, body: &[u8]) -> io::Result<Self> {
        let mut parts = Parts::new(body);
        let program = parts.u32()?;
        Ok(match kind {
            Kind::Hello => Self::Hello { number: program },
            Kind::Opened => Self::Opened {
                program,
                rings: parts.u32()?,
                abilities: parts.rest().to_vec(),
            },
            Kind::Placed => Self::Placed {
                section: program,
                found: parts.u32()? != 0,
            },
            Kind::Freed => Self::Freed {
                program,
                resource: parts.u32()?,
            },
            Kind::Retired => Self::Retired {
                program,
                ring: parts.u32()?,
                fence: parts.u64()?,
            },
            Kind::Lost => Self::Lost { program },
            other => return Err(Self::wrong(other)),
        })
    }
}
