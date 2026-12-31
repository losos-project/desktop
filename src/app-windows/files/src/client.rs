//! The little that is asked without a mount: where the person's home is.

use std::io::{self, Read, Write};

use crate::{
    codes::{Answer, Request},
    packet::Packet,
    reply::Reply,
};

/// The other end of a [`Server`](crate::Server).
#[derive(Debug)]
pub struct Client<From, To> {
    from: From,
    to: To,
}

impl<From: Read, To: Write> Client<From, To> {
    pub const fn new(from: From, to: To) -> Self {
        Self { from, to }
    }

    /// The home folder of whom the server runs as, as SFTP writes it.
    ///
    /// # Errors
    /// If the connection breaks, or the other end is no such server.
    pub fn home(&mut self) -> io::Result<String> {
        let odd = || io::Error::other("the system's file server answered with something else");
        let hello = Reply::of(Request::Init as u8).number(3);
        self.ask(hello, Answer::Version)?;
        let question = Reply::of(Request::RealPath as u8).number(1).text(b".");
        let answer = self.ask(question, Answer::Names)?;
        let mut packet = Packet::new(&answer);
        let mut path = || {
            packet.byte().ok()?;
            packet.number().ok()?;
            packet.number().ok()?;
            String::from_utf8(packet.text().ok()?.to_vec()).ok()
        };
        path().ok_or_else(odd)
    }

    fn ask(&mut self, question: Reply, wanted: Answer) -> io::Result<Vec<u8>> {
        question.send(&mut self.to)?;
        self.to.flush()?;
        let answer = Packet::next(&mut self.from)?
            .ok_or_else(|| io::Error::other("the system's file server hung up"))?;
        if answer.first() == Some(&(wanted as u8)) {
            return Ok(answer);
        }
        Err(io::Error::other(
            "the system's file server refused the question",
        ))
    }
}
