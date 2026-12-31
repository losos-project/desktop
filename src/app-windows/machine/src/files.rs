//! The machine's files, for whatever started this program: sshfs, which
//! speaks SFTP on this program's standard input and output.

use std::{
    fs::File,
    io,
    net::Shutdown,
    os::{
        fd::{AsFd as _, BorrowedFd},
        unix::net::UnixStream,
    },
    thread,
};

/// Passes everything on, both ways.
#[derive(Clone, Copy, Debug)]
pub struct Files;

impl Files {
    /// # Errors
    /// If either side breaks off in the middle.
    pub fn pass(machine: &UnixStream) -> io::Result<()> {
        let mut to = machine.try_clone()?;
        let mut asked = Self::whole(io::stdin().as_fd())?;
        thread::spawn(move || {
            // Whoever asked is done when it closes its end.
            let _ = io::copy(&mut asked, &mut to);
            let _ = to.shutdown(Shutdown::Both);
        });
        let mut from = machine;
        io::copy(&mut from, &mut Self::whole(io::stdout().as_fd())?)?;
        Ok(())
    }

    /// The same file without Rust's own buffer, which would keep an answer
    /// back until the end of a line.
    fn whole(file: BorrowedFd) -> io::Result<File> {
        Ok(File::from(file.try_clone_to_owned()?))
    }
}
