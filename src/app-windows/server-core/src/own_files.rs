//! The guest's own files, over a connection that is for nothing else.

use std::io::{self, Read, Write};

use app_windows_files::Server;

use crate::Session;

/// What is written here goes out on the connection.
pub struct OwnFiles<'a>(&'a Session);

impl<'a> OwnFiles<'a> {
    /// Serves them until the host hangs up.
    pub fn serve(session: &'a Session, from: impl Read) {
        if let Err(e) = Server::serve(from, Self(session)) {
            eprintln!("connection {}: files: {e}", session.id());
        }
    }
}

impl Write for OwnFiles<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.bytes(bytes.to_vec())?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
