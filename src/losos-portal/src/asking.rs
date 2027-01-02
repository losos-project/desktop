//! A question that derisk's portal in the portal machine has for the person,
//! put to them in the prompt their session on the host already draws for its
//! own. `losos-portal agent` takes it there, the relay lets it through, and
//! `losos-portal question` asks, as the person. What the session says comes
//! back a line at a time, each in a frame, until either end hangs up.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;

use serde_json::{json, Value};

use crate::stream::Stream;
use crate::{read_frame, read_json, write_frame, write_json, Request};

/// One question, in derisk's own words for it.
pub struct Asking {
    question: Value,
}

impl Asking {
    /// What `request`, a line to the session's socket, asks the person.
    #[must_use]
    pub fn of(request: &Value) -> Option<Self> {
        (request["method"] == "question").then(|| Asking {
            question: request["question"].clone(),
        })
    }

    /// The agent socket of the person's session, for a helper run as them.
    ///
    /// # Errors
    /// If there is no session to reach.
    pub fn session() -> io::Result<UnixStream> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR")
            .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set"))?;
        UnixStream::connect(Path::new(&runtime).join("derisk/agent.sock"))
    }

    /// Whether the portal machine may ask it. A password is the host's alone
    /// to ask for: in this prompt the person trusts that it is.
    fn is_allowed(&self) -> bool {
        match &self.question["fields"] {
            Value::Null => true,
            Value::Array(fields) => fields.iter().all(|field| {
                field.is_object() && matches!(field["secret"], Value::Null | Value::Bool(false))
            }),
            _ => false,
        }
    }

    /// In the portal machine: asks over `relay` for derisk's portal at
    /// `portal`, which takes the question back by hanging up.
    ///
    /// # Errors
    /// If the relay goes away before it has said anything.
    pub(crate) fn carry(&self, mut relay: impl Stream, mut portal: UnixStream) -> io::Result<()> {
        write_json(&mut relay, &Request::Question)?;
        write_json(&mut relay, &self.question)?;
        let (mut waits, over) = (portal.try_clone()?, relay.try_clone()?);
        thread::spawn(move || {
            let _ = io::copy(&mut waits, &mut io::sink());
            over.shutdown();
        });
        while let Some(mut line) = read_frame(&mut relay)? {
            line.push(b'\n');
            portal.write_all(&line)?;
        }
        portal.shutdown(std::net::Shutdown::Both)
    }

    /// On the host as the person: asks the question in `input` on `session`,
    /// whose lines go to `out`. The end of `input` takes it back.
    ///
    /// # Errors
    /// If `input` has no question, or the session or `out` goes away.
    pub fn ask(
        mut input: impl Read + Send + 'static,
        mut out: impl Write,
        session: impl FnOnce() -> io::Result<UnixStream>,
    ) -> io::Result<()> {
        let question = read_json(&mut input)?;
        let asking = Asking { question };
        let asked = if asking.is_allowed() {
            session()
        } else {
            Err(io::Error::other("only the host asks for a password"))
        };
        let mut session = match asked {
            Ok(session) => session,
            Err(e) => {
                return write_json(&mut out, &json!({"ok": false, "error": e.to_string()}));
            }
        };
        let request = json!({"method": "question", "question": asking.question});
        session.write_all(format!("{request}\n").as_bytes())?;
        let over = session.try_clone()?;
        thread::spawn(move || {
            let _ = io::copy(&mut input, &mut io::sink());
            let _ = over.shutdown(std::net::Shutdown::Both);
        });
        for line in BufReader::new(session).lines() {
            write_frame(&mut out, line?.as_bytes())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
