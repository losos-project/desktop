//! What the host asks of its half in the machine, as it arrives.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::PathBuf;

use losos_vm_call::decode_args;

use crate::{Files, Size, Tag, Token};

/// One command to run, and the files that came with it, which go when this
/// is dropped.
#[derive(Debug)]
pub struct Job {
    pub token: Token,
    pub args: Vec<String>,
    /// `TERM`, when the command gets a terminal.
    pub terminal: Option<String>,
    pub size: Option<Size>,
}

impl Job {
    /// Reads up to the arguments, which come last.
    ///
    /// # Errors
    /// The host hangs up or sends something else, or a file cannot be kept.
    pub fn receive(token: Token, input: &mut impl Read) -> io::Result<Job> {
        let mut job = Job {
            token,
            args: Vec::new(),
            terminal: None,
            size: None,
        };
        let mut files = 0;
        let mut file: Option<File> = None;
        while let Some((tag, payload)) = Tag::receive(input)? {
            match (tag, &mut file) {
                (Tag::File, _) => {
                    file = Some(job.keep(files, &Self::text(payload)?)?);
                    files += 1;
                }
                (Tag::FileData, Some(file)) => file.write_all(&payload)?,
                (Tag::Terminal, _) => job.terminal = Some(Self::text(payload)?),
                (Tag::Size, _) => job.size = Size::decode(&payload),
                (Tag::Args, _) => {
                    job.args = decode_args(&payload)?;
                    return Ok(job);
                }
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        Err(io::ErrorKind::UnexpectedEof.into())
    }

    fn text(payload: Vec<u8>) -> io::Result<String> {
        String::from_utf8(payload).map_err(|_| io::ErrorKind::InvalidData.into())
    }

    /// Makes the file numbered `index`. Its directory must be new: the
    /// machine's user could have put something in its place.
    fn keep(&self, index: usize, name: &str) -> io::Result<File> {
        if name.is_empty() || name.contains('/') {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if index == 0 {
            fs::create_dir(self.token.directory())?;
        }
        let place: PathBuf = Files::place(&self.token, index);
        fs::create_dir(&place)?;
        File::create_new(place.join(name))
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.token.directory());
    }
}
