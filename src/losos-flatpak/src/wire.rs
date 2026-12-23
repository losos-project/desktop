//! What the two halves say to each other: losos-vm-call's frames, with a few
//! more kinds for the terminal and for files that go along.

use std::io::{self, Read, Write};

use losos_vm_call as call;

/// The kinds of frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tag {
    /// From the machine, first: the token the host gave it.
    Hello,
    /// A file that goes along: its name. Its contents follow.
    File,
    /// A piece of that file.
    FileData,
    /// The command gets a terminal: the value of `TERM`.
    Terminal,
    /// The terminal's size, at the start and whenever it changes.
    Size,
    /// The command's arguments. It starts when they arrive.
    Args,
    /// A piece of its input.
    Input,
    /// Its input ended.
    InputEnd,
    /// A piece of its output.
    Output,
    /// A piece of its errors.
    Errors,
    /// How it exited. The last frame.
    Exit,
}

impl Tag {
    /// Every kind, to find one by its byte.
    pub const ALL: [Tag; 11] = [
        Tag::Hello,
        Tag::File,
        Tag::FileData,
        Tag::Terminal,
        Tag::Size,
        Tag::Args,
        Tag::Input,
        Tag::InputEnd,
        Tag::Output,
        Tag::Errors,
        Tag::Exit,
    ];

    /// The byte it is on the wire.
    #[must_use]
    pub fn byte(self) -> u8 {
        match self {
            Tag::Hello => b'H',
            Tag::File => b'F',
            Tag::FileData => b'D',
            Tag::Terminal => b'T',
            Tag::Size => b'S',
            Tag::Args => call::ARGS,
            Tag::Input => call::STDIN,
            Tag::InputEnd => call::STDIN_END,
            Tag::Output => call::STDOUT,
            Tag::Errors => call::STDERR,
            Tag::Exit => call::EXIT,
        }
    }

    /// Writes a frame of this kind.
    ///
    /// # Errors
    /// The connection.
    pub fn send(self, out: &mut impl Write, payload: &[u8]) -> io::Result<()> {
        call::write_frame(out, self.byte(), payload)
    }

    /// Reads the next frame, or `None` where the other side hung up.
    ///
    /// # Errors
    /// The connection, or a kind of frame there is not.
    pub fn receive(input: &mut impl Read) -> io::Result<Option<(Tag, Vec<u8>)>> {
        let Some((byte, payload)) = call::read_frame(input)? else {
            return Ok(None);
        };
        Tag::ALL
            .into_iter()
            .find(|tag| tag.byte() == byte)
            .map(|tag| Some((tag, payload)))
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "an unknown frame"))
    }
}

/// The size of a terminal, in characters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Size {
    pub rows: u16,
    pub columns: u16,
}

impl Size {
    /// The payload of a [`Tag::Size`] frame.
    #[must_use]
    pub fn encode(self) -> [u8; 4] {
        let ([a, b], [c, d]) = (self.rows.to_be_bytes(), self.columns.to_be_bytes());
        [a, b, c, d]
    }

    /// The size in such a payload.
    #[must_use]
    pub fn decode(payload: &[u8]) -> Option<Size> {
        let [a, b, c, d] = *payload else {
            return None;
        };
        Some(Size {
            rows: u16::from_be_bytes([a, b]),
            columns: u16::from_be_bytes([c, d]),
        })
    }
}

/// What one run of the command is known by: a random number the host hands
/// the machine through the guest agent, so that nothing else that connects
/// is taken for it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Token(String);

impl Token {
    /// A new one.
    ///
    /// # Errors
    /// The kernel's random numbers cannot be read.
    pub fn new() -> io::Result<Token> {
        let mut bytes = [0u8; 16];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        Ok(Token(format!("{:032x}", u128::from_be_bytes(bytes))))
    }

    /// One the host sent. It names a unit and a directory, so only
    /// hexadecimal digits will do.
    #[must_use]
    pub fn parse(text: &str) -> Option<Token> {
        let text = text.trim();
        (text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| Token(text.to_owned()))
    }

    /// Its digits.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }

    /// The systemd unit the command runs as in the machine.
    #[must_use]
    pub fn unit(&self) -> String {
        format!("losos-flatpak-{}.service", self.0)
    }

    /// Where the files that go along are put in the machine: on its disk, as
    /// a `.flatpak` can be larger than its memory. The sandbox Nix runs the
    /// tests in has no `/var/tmp`.
    #[must_use]
    pub fn directory(&self) -> String {
        let place = if cfg!(test) { "/tmp" } else { "/var/tmp" };
        format!("{place}/losos-flatpak-{}", self.0)
    }
}
