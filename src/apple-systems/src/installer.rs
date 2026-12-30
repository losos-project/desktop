//! What is asked of iDroid's helper inside iOS and iPadOS: to install an
//! app, to open an address and to say where the device is.

use std::{
    fs,
    io::{Read as _, Write as _},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{places::Places, system::System};

/// The helper's socket. It is beside the system's root and not in it, so
/// that no app in the system can reach it.
pub struct Installer {
    socket: PathBuf,
    root: PathBuf,
}

impl Installer {
    /// The most of an answer that is read.
    const ANSWER: u64 = 1 << 20;
    /// A large app takes minutes to unpack and sign.
    const PATIENCE: Duration = Duration::from_mins(30);

    pub fn of(places: &Places) -> Self {
        Self {
            socket: places.data().join("idroid-daemon.sock"),
            root: places.root(),
        }
    }

    /// Installs the app in the `.ipa` at `file`.
    pub fn install(&self, system: System, file: &Path) -> Result<(), String> {
        if !file.is_file() {
            return Err(format!("{} is not a file", file.display()));
        }
        self.is_there(system)?;
        // The helper reads it from the system's own files, and removes it.
        let name = format!("losos-{}.ipa", std::process::id());
        let inside = self.root.join("private/var/tmp").join(&name);
        let installed = fs::copy(file, &inside)
            .map_err(|error| error.to_string())
            .and_then(|_| {
                let path = format!("/private/var/tmp/{name}");
                self.ask("apps.install", &json!({ "path": path }))
            });
        // Gone already unless it was refused.
        let _ = fs::remove_file(&inside);
        installed.map(drop)
    }

    /// Opens an address, as a tap on a link in the system would.
    pub fn open(&self, system: System, url: &str) -> Result<(), String> {
        self.is_there(system)?;
        let question = json!({ "url": url, "approve": true });
        self.ask("apps.open_url", &question).map(drop)
    }

    /// Has the system's location services say it is in Bratislava.
    pub fn locate(&self) -> Result<(), String> {
        let place = json!({ "latitude": 48.1486, "longitude": 17.1077 });
        self.ask("location.set", &place).map(drop)
    }

    fn is_there(&self, system: System) -> Result<(), String> {
        let name = system.name();
        if !system.has_helpers() {
            return Err(format!("{name} has no installer of its own"));
        }
        UnixStream::connect(&self.socket)
            .map(drop)
            .map_err(|_| format!("{name} is not running"))
    }

    fn ask(&self, method: &str, params: &Value) -> Result<Value, String> {
        let body = json!({ "method": method, "params": params, "id": "1" }).to_string();
        let request = format!(
            "POST /v1/rpc HTTP/1.1\r\nHost: losos\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let exchange = || -> std::io::Result<Vec<u8>> {
            let mut stream = UnixStream::connect(&self.socket)?;
            stream.set_read_timeout(Some(Self::PATIENCE))?;
            stream.write_all(request.as_bytes())?;
            Self::answer(&mut stream)
        };
        let answer = exchange().map_err(|error| format!("no answer: {error}"))?;
        Self::result(&answer)
    }

    /// Reads one answer to its end. The helper leaves the connection open
    /// after it for up to half a minute.
    fn answer(stream: &mut UnixStream) -> std::io::Result<Vec<u8>> {
        let mut answer = Vec::new();
        let mut buffer = [0; 4096];
        while !Self::is_whole(&answer) && answer.len() as u64 <= Self::ANSWER {
            let length = stream.read(&mut buffer)?;
            if length == 0 {
                break;
            }
            answer.extend_from_slice(&buffer[..length]);
        }
        Ok(answer)
    }

    fn is_whole(answer: &[u8]) -> bool {
        Self::split(answer).is_some_and(|(head, body)| {
            head.lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .and_then(|(_, length)| length.trim().parse().ok())
                .is_some_and(|length: usize| body.len() >= length)
        })
    }

    fn split(answer: &[u8]) -> Option<(&str, &[u8])> {
        let end = answer.windows(4).position(|four| four == b"\r\n\r\n")?;
        let head = std::str::from_utf8(&answer[..end]).ok()?;
        Some((head, &answer[end + 4..]))
    }

    fn result(answer: &[u8]) -> Result<Value, String> {
        let unclear = || "its helper gave no clear answer".to_owned();
        let (head, body) = Self::split(answer).ok_or_else(unclear)?;
        let is_good = head.split(' ').nth(1).is_some_and(|code| code == "200");
        let mut reply: Value = serde_json::from_slice(body).map_err(|_| unclear())?;
        match reply["error"]["message"].as_str() {
            Some(why) => Err(why.to_owned()),
            None if is_good => Ok(reply["result"].take()),
            None => Err(unclear()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_helpers_answers() {
        let good = b"HTTP/1.1 200 OK\r\ncontent-length: 27\r\n\r\n{\"result\":{\"upgraded\":true}}";
        assert!(Installer::is_whole(good) && !Installer::is_whole(&good[..50]));
        assert_eq!(Installer::result(good).unwrap()["upgraded"], true);
        let bad = b"HTTP/1.1 400 Bad\r\n\r\n{\"error\":{\"code\":\"x\",\"message\":\"The app is encrypted\"}}";
        assert_eq!(Installer::result(bad).unwrap_err(), "The app is encrypted");
        assert!(Installer::result(b"HTTP/1.1 500 No\r\n\r\n{}").is_err());
    }
}
