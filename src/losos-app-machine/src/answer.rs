//! What crosses from the host to a machine that asks for its app's secret.

use std::fmt;
use std::io::{BufRead, Error, ErrorKind, Read, Result, Write};

/// What both sides call the portal's things.
#[derive(Clone, Copy, Debug)]
pub enum Portal {
    Name,
    Path,
    Secret,
    RetrieveSecret,
    Request,
    Response,
}

impl Portal {
    pub const fn text(self) -> &'static str {
        match self {
            Self::Name => "org.freedesktop.portal.Desktop",
            Self::Path => "/org/freedesktop/portal/desktop",
            Self::Secret => "org.freedesktop.portal.Secret",
            Self::RetrieveSecret => "RetrieveSecret",
            Self::Request => "org.freedesktop.portal.Request",
            Self::Response => "Response",
        }
    }
}

/// How a portal's request ends, of the three ways it may.
#[derive(Clone, Copy, Debug)]
#[repr(u32)]
pub enum Reply {
    Given = 0,
    Failed = 2,
}

impl Reply {
    pub const fn number(self) -> u32 {
        self as u32
    }
}

/// The end of a request, with the secret if there is one. A line with the
/// portal's own name on the bus comes before it, as soon as the portal has
/// taken the request. The length is said, so that a connection that breaks
/// does not pass a part of a secret for all of it.
#[derive(Eq, PartialEq)]
pub struct Answer {
    pub reply: u32,
    pub secret: Vec<u8>,
}

/// Without the secret, for whatever prints one.
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answer")
            .field("reply", &self.reply)
            .finish_non_exhaustive()
    }
}

impl Answer {
    pub const fn none() -> Self {
        Self {
            reply: Reply::Failed.number(),
            secret: Vec::new(),
        }
    }

    pub fn write(&self, mut to: impl Write) -> Result<()> {
        writeln!(to, "{} {}", self.reply, self.secret.len())?;
        to.write_all(&self.secret)
    }

    pub fn read(mut from: impl BufRead) -> Result<Self> {
        let line = Self::line(&mut from)?;
        let (reply, length) = line.split_once(' ').ok_or(ErrorKind::InvalidData)?;
        let number = |text: &str| text.parse::<u32>().map_err(Error::other);
        let (reply, length) = (number(reply)?, number(length)?);
        let mut secret = Vec::new();
        if from.take(length.into()).read_to_end(&mut secret)? as u64 != u64::from(length) {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        Ok(Self { reply, secret })
    }

    /// One whole line, without its end.
    pub fn line(mut from: impl BufRead) -> Result<String> {
        let mut line = String::new();
        from.read_line(&mut line)?;
        if line.pop() == Some('\n') {
            return Ok(line);
        }
        Err(ErrorKind::UnexpectedEof.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_arrives_whole_or_not_at_all() {
        let answer = Answer {
            reply: 0,
            secret: b"\n0 1\xff".to_vec(),
        };
        let mut sent = Vec::new();
        answer.write(&mut sent).unwrap();
        assert_eq!(Answer::read(sent.as_slice()).unwrap(), answer);
        for end in 0..sent.len() {
            assert!(Answer::read(&sent[..end]).is_err(), "{end}");
        }
        assert!(!format!("{answer:?}").contains("255"));
    }
}
