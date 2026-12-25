//! Joining and leaving, which change what every login trusts, so only root
//! does them: `losos-login-bridge serve`, one process per connection to
//! [`crate::SOCKET`] (nixos/modules/company.nix), asks polkit about the
//! process at the other end (`org.losos.login-bridge.join`, an
//! administrator's password) before it reads a request.
//!
//! One JSON request a connection, one JSON answer back:
//!
//! ```text
//! {"join": {"host", "fingerprint", "user", "password", "code"?, "publicName"?, "adminGroups"?}}
//!   -> {"joined": {...}, "directory": bool} | {"error", "needCode"?}
//! {"leave": {}}
//!   -> {"left": true} | {"error"}
//! ```
//!
//! Joining signs in to the box's LosOS Login as `user`, who must be one of
//! its administrators, reads which edge the box goes through (`GET
//! /api/edge`), and refuses a box that is not behind a gateway on the
//! company's network: that gateway is what the computer is joined to. It
//! then asks the box for a token of the computer's own (`POST
//! /api/devices/directory`), which [`crate::sync`] reads the people list
//! with, and keeps it in [`crate::DIRECTORY_TOKEN_FILE`].

mod caller;
mod joining;
mod request;

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::Path,
};

use serde_json::{json, Value};

use crate::{Error, DIRECTORY_TOKEN_FILE, JOINED_FILE, SOCKET};

pub use caller::ACTION;
pub use joining::{join, normalize_fingerprint};
pub use request::{JoinRequest, Joining, Request};

use caller::allowed;

/// Serves the one connection systemd handed over as stdin.
///
/// # Errors
/// When polkit cannot be asked, or the connection breaks.
pub fn serve(stream: &UnixStream) -> Result<(), Error> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream.try_clone()?;
    let answer = if allowed(stream)? {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        match serde_json::from_str::<Request>(&line) {
            Ok(Request::Join(request)) => join(&request, Path::new(JOINED_FILE)).to_json(),
            Ok(Request::Leave {}) => {
                let gone = |path: &str| match std::fs::remove_file(path) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                    _ => Ok(()),
                };
                match gone(JOINED_FILE).and_then(|()| gone(DIRECTORY_TOKEN_FILE)) {
                    Ok(()) => json!({ "left": true }),
                    Err(e) => json!({ "error": e.to_string() }),
                }
            }
            Err(e) => json!({ "error": format!("not a request: {e}") }),
        }
    } else {
        json!({ "error": "Only an administrator of this computer can join it to a company or take it out." })
    };
    writeln!(writer, "{answer}")?;
    Ok(())
}

/// Sends `request` to the service and returns its answer.
///
/// # Errors
/// When the service is not there, hangs up or answers no JSON.
pub fn call(request: &Request) -> Result<Value, Error> {
    let stream = UnixStream::connect(SOCKET).map_err(|e| Error::new(format!("{SOCKET}: {e}")))?;
    let mut writer = stream.try_clone()?;
    let request = serde_json::to_string(request).map_err(|e| Error::new(e.to_string()))?;
    writeln!(writer, "{request}")?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    serde_json::from_str(&line)
        .map_err(|e| Error::new(format!("the service answered {line:?}: {e}")))
}
