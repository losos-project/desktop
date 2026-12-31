//! `losos-ping <address> <public key>`, which ping.nix runs every few hours.

use std::{env, fs, path::PathBuf};

use losos_ping::{Choice, Https, Key, Tokens};
use losos_trace::Stderr;
use miette::{IntoDiagnostic, Result, bail, miette};
use time::OffsetDateTime;

/// The program.
struct Program;

impl Program {
    /// A folder of the XDG base directories, or its place in the home.
    fn folder(variable: &str, place: &str) -> Result<PathBuf> {
        if let Some(folder) = env::var_os(variable).filter(|folder| !folder.is_empty()) {
            return Ok(folder.into());
        }
        let home = env::var_os("HOME").ok_or_else(|| miette!("HOME is not set"))?;
        Ok(PathBuf::from(home).join(place))
    }

    fn run() -> Result<()> {
        let arguments: Vec<String> = env::args().skip(1).collect();
        let [address, key] = arguments.as_slice() else {
            bail!("usage: losos-ping <address> <public key>");
        };
        let state = Self::folder("XDG_STATE_HOME", ".local/state")?.join("losos");
        // Older systems made an id for everyone from this.
        let secret = state.join("ping-secret");
        if secret.exists() {
            fs::remove_file(secret).into_diagnostic()?;
        }
        let tokens = Tokens::new(state.join("ping-tokens"));
        let settings = Self::folder("XDG_CONFIG_HOME", ".config")?.join("derisk/settings.conf");
        match Choice::of(&fs::read_to_string(settings).unwrap_or_default()) {
            Choice::Leave => tokens.clear(),
            Choice::Count => {
                let key = Key::parse(&fs::read_to_string(key).into_diagnostic()?)?;
                let today = OffsetDateTime::now_utc().date();
                tokens.step(today, &key, &Https::new(address))
            }
        }
    }
}

fn main() -> Result<()> {
    Stderr::init("info");
    Program::run()
}
