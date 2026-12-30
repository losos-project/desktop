use std::io;

use crate::frame::Message;
use crate::kind::Kind;
use crate::parts::{Body, Parts};

/// What windows-card-server answers a program's driver.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    /// What the renderer can do, or nothing: the program draws without it.
    Opened { rings: u32, abilities: Vec<u8> },
    /// The memory that was asked for, by the number that the renderer knows
    /// it by, and its section's handle in the program. Both are 0 when there
    /// was no memory.
    Allocated {
        resource: u32,
        section: u64,
        offset: u64,
    },
    /// All that was submitted on `ring` up to `fence` is done.
    Retired { ring: u32, fence: u64 },
}

impl Message for Answer {
    fn kind(&self) -> Kind {
        match self {
            Self::Opened { .. } => Kind::Opened,
            Self::Allocated { .. } => Kind::Allocated,
            Self::Retired { .. } => Kind::Retired,
        }
    }

    fn write(&self, body: &mut Vec<u8>) {
        match self {
            Self::Opened { rings, abilities } => Body::new(body)
                .u32(u32::from(!abilities.is_empty()))
                .u32(*rings)
                .bytes(abilities),
            Self::Allocated {
                resource,
                section,
                offset,
            } => Body::new(body)
                .u32(*resource)
                .u32(0)
                .u64(*section)
                .u64(*offset),
            Self::Retired { ring, fence } => Body::new(body).u32(*ring).u32(0).u64(*fence),
        };
    }

    fn read(kind: Kind, body: &[u8]) -> io::Result<Self> {
        let mut parts = Parts::new(body);
        let first = parts.u32()?;
        match kind {
            Kind::Opened => Ok(Self::Opened {
                rings: parts.u32()?,
                abilities: parts.rest().to_vec(),
            }),
            Kind::Allocated => {
                parts.pad()?;
                Ok(Self::Allocated {
                    resource: first,
                    section: parts.u64()?,
                    offset: parts.u64()?,
                })
            }
            Kind::Retired => {
                parts.pad()?;
                Ok(Self::Retired {
                    ring: first,
                    fence: parts.u64()?,
                })
            }
            other => Err(Self::wrong(other)),
        }
    }
}
