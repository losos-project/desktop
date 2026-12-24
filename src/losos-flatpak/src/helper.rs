//! `losos-flatpak-guest`, this program's half in the machine.
//!
//! The machine keeps the system it was made with, however new the host is,
//! so its half comes from the host: written to its `/run` through the guest
//! agent, once for each start of the machine.

use std::path::Path;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use miette::{IntoDiagnostic, WrapErr, miette};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{Agent, Token};

/// The machine's half, as the host has it.
pub struct Helper {
    program: Vec<u8>,
    /// Where it goes in the machine: named by its digest, so a newer host's
    /// never meets an older one.
    pub path: String,
}

impl Helper {
    /// As much of it as goes in one call. libvirt hands the agent's socket
    /// what fits its buffer, about 200 KiB of text here, and a longer call
    /// stops there for good, along with the agent.
    const PIECE: usize = 64 * 1024;

    /// Reads it from beside this program, `../libexec/losos-flatpak-guest`.
    ///
    /// # Errors
    /// It is not there.
    pub fn read() -> miette::Result<Helper> {
        let here = std::env::current_exe().into_diagnostic()?;
        let path = here
            .parent()
            .and_then(Path::parent)
            .unwrap_or(Path::new("/"))
            .join("libexec/losos-flatpak-guest");
        let program = std::fs::read(&path)
            .into_diagnostic()
            .wrap_err_with(|| format!("cannot read {}", path.display()))?;
        Ok(Self::of(program))
    }

    /// The helper with these contents.
    #[must_use]
    pub fn of(program: Vec<u8>) -> Helper {
        use std::fmt::Write;
        let digest =
            Sha256::digest(&program)
                .iter()
                .take(8)
                .fold(String::new(), |mut text, byte| {
                    let _ = write!(text, "{byte:02x}");
                    text
                });
        Helper {
            program,
            path: format!("/run/losos-flatpak-guest-{digest}"),
        }
    }

    /// Puts it in the machine, unless it is there.
    ///
    /// # Errors
    /// The machine does not take it.
    pub fn install(&self, agent: &Agent, token: &Token) -> miette::Result<()> {
        if let Ok(handle) = Self::open(agent, &self.path, "r") {
            return Self::close(agent, &handle);
        }
        // Under a name of its own until it is whole, as two may be at it.
        let part = format!("{}.{}", self.path, token.text());
        let handle = Self::open(agent, &part, "w")?;
        for piece in self.program.chunks(Self::PIECE) {
            agent.call(
                "guest-file-write",
                &json!({ "handle": handle, "buf-b64": STANDARD.encode(piece) }),
            )?;
        }
        Self::close(agent, &handle)?;
        let script = r#"chmod 0755 "$0" && mv -f "$0" "$1""#;
        let shell = "/run/current-system/sw/bin/bash";
        let pid = agent.spawn(shell, &["-lc", script, &part, &self.path], "")?;
        loop {
            match agent.ended(pid)? {
                Some(ended) if ended.success => return Ok(()),
                Some(ended) => {
                    return Err(miette!(
                        "cannot set the Flatpak machine up: {}",
                        ended.errors
                    ));
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    fn open(agent: &Agent, path: &str, mode: &str) -> miette::Result<Value> {
        agent.call("guest-file-open", &json!({ "path": path, "mode": mode }))
    }

    fn close(agent: &Agent, handle: &Value) -> miette::Result<()> {
        agent
            .call("guest-file-close", &json!({ "handle": handle }))
            .map(drop)
    }
}
