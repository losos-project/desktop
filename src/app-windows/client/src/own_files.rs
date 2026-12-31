//! The guest's own files, for whatever started this program: sshfs, which
//! speaks SFTP on this program's standard input and output.

use std::fs::File;
use std::io::{self, Write};
use std::net::{Shutdown, TcpStream};
use std::os::fd::{AsFd, BorrowedFd};
use std::thread;

use app_windows_protocol::{self as protocol, Message};

use crate::link::{Target, Writer};
use crate::options::Options;

/// A connection that is for nothing but them.
pub struct OwnFiles;

impl OwnFiles {
    /// Passes everything on, both ways, until either side is done.
    pub fn pass(options: &Options) -> Result<(), String> {
        let (_, out, mut reader) = options.waiting(Target::dial)?;
        let pass = move || {
            let line = reader.get_ref().get_ref().try_clone()?;
            let mut asked = Self::whole(io::stdin().as_fd())?;
            thread::spawn(move || {
                // Whoever asked is done when it closes its end.
                let _ = Self::ask(&mut asked, out);
                let _ = TcpStream::shutdown(&line, Shutdown::Both);
            });
            io::copy(&mut reader, &mut Self::whole(io::stdout().as_fd())?)
        };
        pass().map(drop).map_err(|e: io::Error| e.to_string())
    }

    fn ask(from: &mut File, mut out: Writer) -> io::Result<()> {
        protocol::write(&mut out, &Message::Files)?;
        let mut piece = vec![0; 256 << 10];
        loop {
            // The guest may have to answer before anything more comes.
            out.flush()?;
            match io::Read::read(from, &mut piece)? {
                0 => return Ok(()),
                length => out.write_all(&piece[..length])?,
            }
        }
    }

    /// The same file without Rust's own buffer, which would keep an answer
    /// back until the end of a line.
    fn whole(file: BorrowedFd) -> io::Result<File> {
        Ok(File::from(file.try_clone_to_owned()?))
    }
}
