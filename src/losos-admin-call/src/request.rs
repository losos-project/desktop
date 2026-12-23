//! What a caller sends: the command's arguments and its standard input.

use std::io::{self, Read, Write};

use losos_vm_call::{decode_args, encode_args, read_frame, write_frame, ARGS, STDIN, STDIN_END};

/// One call, as it crosses the socket.
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub args: Vec<String>,
    pub input: Vec<u8>,
}

impl Request {
    /// The most input a call carries. A pipe holds as much, so the command
    /// is handed all of it at once, whether it reads it or not.
    const MAX_INPUT: usize = 64 * 1024;

    /// A request with everything `input` has.
    pub fn new(args: &[String], input: impl Read) -> io::Result<Self> {
        let mut all = Vec::new();
        let limit = Self::MAX_INPUT as u64 + 1;
        input.take(limit).read_to_end(&mut all)?;
        Self::within_limit(all.len())?;
        Ok(Self {
            args: args.to_vec(),
            input: all,
        })
    }

    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        write_frame(out, ARGS, &encode_args(&self.args))?;
        write_frame(out, STDIN, &self.input)?;
        write_frame(out, STDIN_END, &[])
    }

    pub fn read(from: &mut impl Read) -> io::Result<Self> {
        let args = match read_frame(from)? {
            Some((ARGS, payload)) => decode_args(&payload)?,
            _ => return Err(Self::invalid("the call does not start with arguments")),
        };
        let mut input = Vec::new();
        loop {
            match read_frame(from)? {
                Some((STDIN, piece)) => {
                    Self::within_limit(input.len() + piece.len())?;
                    input.extend(piece);
                }
                Some((STDIN_END, _)) => return Ok(Self { args, input }),
                _ => return Err(Self::invalid("the call ended early")),
            }
        }
    }

    fn within_limit(length: usize) -> io::Result<()> {
        if length > Self::MAX_INPUT {
            return Err(Self::invalid("the input is longer than 64 KiB"));
        }
        Ok(())
    }

    fn invalid(why: &str) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_crosses_whole() {
        let args = ["set".to_owned(), "mullvad".to_owned()];
        let sent = Request::new(&args, &b"[Interface]\n"[..]).unwrap();
        let mut wire = Vec::new();
        sent.write(&mut wire).unwrap();
        assert_eq!(Request::read(&mut wire.as_slice()).unwrap(), sent);
    }

    #[test]
    fn a_request_that_breaks_off_is_refused() {
        let mut wire = Vec::new();
        Request::new(&[], &b"token"[..])
            .unwrap()
            .write(&mut wire)
            .unwrap();
        // Without its last frame, the end of the input.
        wire.truncate(wire.len() - 5);
        assert!(Request::read(&mut wire.as_slice()).is_err());
        assert!(Request::read(&mut &b""[..]).is_err());
    }

    #[test]
    fn too_much_input_is_refused_at_both_ends() {
        let long = vec![b'a'; Request::MAX_INPUT + 1];
        assert!(Request::new(&[], long.as_slice()).is_err());
        let mut wire = Vec::new();
        let request = Request {
            args: Vec::new(),
            input: long,
        };
        request.write(&mut wire).unwrap();
        assert!(Request::read(&mut wire.as_slice()).is_err());
    }
}
