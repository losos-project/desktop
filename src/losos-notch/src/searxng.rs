//! SearXNG, running on this computer for the one search.
//!
//! It listens on a socket only this unit can reach. Which engines it asks
//! is in its settings, which notch.nix writes.

use std::{
    fs,
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use crate::{answer::Answer, error::Error, laptop::Laptop};

pub struct Searxng {
    process: Child,
    socket: PathBuf,
}

impl Searxng {
    pub fn start(socket: &Path) -> Result<Self, Error> {
        let failed = |error: std::io::Error| Error::Tool("searxng-run", error.to_string());
        let process = Command::new("searxng-run")
            .env(
                "SEARXNG_BIND_ADDRESS",
                format!("unix://{}", socket.display()),
            )
            .env("SEARXNG_SECRET", Self::secret().map_err(failed)?)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .map_err(failed)?;
        Ok(Self {
            process,
            socket: socket.to_owned(),
        })
    }

    /// Signs the cookies of a page nobody opens, but it has to have one.
    fn secret() -> std::io::Result<String> {
        Ok(fs::read_to_string("/proc/sys/kernel/random/uuid")?
            .trim()
            .to_owned())
    }

    /// One picture search for the laptop's front.
    pub fn pictures_of(mut self, laptop: &Laptop) -> Result<Answer, Error> {
        let failed = |error: std::io::Error| Error::NoAnswer(error.to_string());
        let mut connection = self.connection()?;
        let request = format!(
            "GET /search?format=json&categories=images&safesearch=2&q={} HTTP/1.0\r\n\
             Host: localhost\r\n\r\n",
            Self::escaped(&format!("{laptop} front"))
        );
        connection.write_all(request.as_bytes()).map_err(failed)?;
        let mut reply = Vec::new();
        connection.read_to_end(&mut reply).map_err(failed)?;
        Answer::from_reply(&reply)
    }

    /// Waits for it to listen: seconds, and up to three minutes on a
    /// computer that is busy or emulated.
    fn connection(&mut self) -> Result<UnixStream, Error> {
        for _ in 0..720 {
            if let Ok(connection) = UnixStream::connect(&self.socket) {
                return Ok(connection);
            }
            if !matches!(self.process.try_wait(), Ok(None)) {
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
        Err(Error::NotStarted)
    }

    /// A text as it stands in an address.
    pub fn escaped(text: &str) -> String {
        text.bytes()
            .map(|byte| match byte {
                b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' => char::from(byte).to_string(),
                _ => format!("%{byte:02X}"),
            })
            .collect()
    }
}

impl Drop for Searxng {
    fn drop(&mut self) {
        // It may have ended by itself, and then there is nothing to stop.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
