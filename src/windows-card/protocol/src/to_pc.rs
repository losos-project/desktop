use std::io;

use crate::ask::{Place, Submission, Use};
use crate::frame::Message;
use crate::kind::Kind;
use crate::parts::{Body, Parts};

/// Random bytes at the start of a large page, by which the PC finds the page
/// in Windows' memory.
pub type Cookie = [u8; 16];

/// What windows-card-server tells the PC. `program` numbers a program from
/// its `Open` to its `Close`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ToPc {
    /// windows-card-server has just started. The PC forgets every program
    /// and section, and answers with the same number.
    Hello {
        number: u32,
    },
    Open {
        program: u32,
        name: String,
    },
    Close {
        program: u32,
    },
    /// New memory, one cookie for each of its large pages.
    Section {
        section: u32,
        cookies: Vec<Cookie>,
    },
    /// Nothing uses that memory any more.
    Drop {
        section: u32,
    },
    Allocate {
        program: u32,
        resource: u32,
        usage: Use,
        place: Place,
    },
    Free {
        program: u32,
        resource: u32,
    },
    Submit {
        program: u32,
        submission: Submission,
    },
}

impl Message for ToPc {
    fn kind(&self) -> Kind {
        match self {
            Self::Hello { .. } => Kind::Hello,
            Self::Open { .. } => Kind::Open,
            Self::Close { .. } => Kind::Close,
            Self::Section { .. } => Kind::Section,
            Self::Drop { .. } => Kind::Drop,
            Self::Allocate { .. } => Kind::Allocate,
            Self::Free { .. } => Kind::Free,
            Self::Submit { .. } => Kind::Submit,
        }
    }

    fn write(&self, body: &mut Vec<u8>) {
        match self {
            Self::Open { program, name } => {
                Body::new(body).u32(*program).bytes(name.as_bytes());
            }
            Self::Hello { number }
            | Self::Close { program: number }
            | Self::Drop { section: number } => {
                Body::new(body).u32(*number);
            }
            Self::Section { section, cookies } => {
                Body::new(body).u32(*section).bytes(cookies.as_flattened());
            }
            Self::Allocate {
                program,
                resource,
                usage,
                place,
            } => {
                Body::new(body)
                    .u32(*program)
                    .u32(*resource)
                    .u32(*usage as u32)
                    .u32(place.section())
                    .u64(place.offset())
                    .u64(place.size());
            }
            Self::Free { program, resource } => {
                Body::new(body).u32(*program).u32(*resource);
            }
            Self::Submit {
                program,
                submission,
            } => {
                Body::new(body).u32(*program);
                submission.write(body);
            }
        }
    }

    fn read(kind: Kind, body: &[u8]) -> io::Result<Self> {
        let mut parts = Parts::new(body);
        let number = parts.u32()?;
        Ok(match kind {
            Kind::Hello => Self::Hello { number },
            Kind::Open => Self::Open {
                program: number,
                name: String::from_utf8_lossy(parts.rest()).into_owned(),
            },
            Kind::Close => Self::Close { program: number },
            Kind::Drop => Self::Drop { section: number },
            Kind::Section => {
                let (cookies, []) = parts.rest().as_chunks() else {
                    return Err(Parts::short());
                };
                Self::Section {
                    section: number,
                    cookies: cookies.to_vec(),
                }
            }
            Kind::Allocate => Self::Allocate {
                program: number,
                resource: parts.u32()?,
                usage: Use::read(&mut parts)?,
                place: Place::new(parts.u32()?, parts.u64()?, parts.u64()?),
            },
            Kind::Free => Self::Free {
                program: number,
                resource: parts.u32()?,
            },
            Kind::Submit => Self::Submit {
                program: number,
                submission: Submission::read(parts)?,
            },
            other => return Err(Self::wrong(other)),
        })
    }
}
