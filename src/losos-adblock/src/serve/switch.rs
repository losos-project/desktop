//! Encrypted DNS's settings on disk: read, watched and changed.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use tracing::warn;

use super::mode::{choice, lines, Mode};
use super::state::modified;
use crate::encrypted;
use crate::lists::Paths;
use crate::upstreams::FORCED;

/// Encrypted DNS while it is on: whom it asks, and whether strictly.
pub struct Encrypted {
    pub servers: Vec<Arc<encrypted::Server>>,
    pub strict: bool,
}

/// Encrypted DNS's settings, three files. The OS's, in the configuration
/// directory: `encrypted-dns`, the servers, and `encrypted-dns-default`,
/// the mode, `off`, `on` or `strict`. The person's, `encrypted-dns` in the
/// state directory: a mode on its first line, which wins over the OS's,
/// and any servers after it, which replace the OS's.
///
/// `FORCED` wins over all three. While it is there, the servers
/// `OVERRIDE` names are the only way out: schizo mode's Tor gateway, whose
/// DNS port keeps each destination's lookups on a circuit of its own and
/// maps `.onion` names, which one resolver behind one encrypted connection
/// would not, or the resolver inside an edge's tunnel. A file of its own
/// because `OVERRIDE` alone does not mean that: in the network machine,
/// which has no resolved, it always holds the network's servers. Both live
/// in /run, so a machine that dies with them in place comes back without
/// them, and the person's own choice was never touched.
pub struct Switch {
    pub own: PathBuf,
    servers: PathBuf,
    default: PathBuf,
    overridden: PathBuf,
}

impl Switch {
    pub fn new(paths: &Paths) -> Self {
        Self {
            own: paths.state.join("encrypted-dns"),
            servers: paths.config.join("encrypted-dns"),
            default: paths.config.join("encrypted-dns-default"),
            overridden: PathBuf::from(FORCED),
        }
    }

    /// When any of the three last changed, to tell whether to read again.
    pub(super) fn stamp(&self) -> [Option<SystemTime>; 4] {
        [
            modified(&self.own),
            modified(&self.servers),
            modified(&self.default),
            modified(&self.overridden),
        ]
    }

    /// Whether `FORCED` is there, and encrypted DNS stands aside.
    pub fn overridden(&self) -> bool {
        !matches!(self.overridden.try_exists(), Ok(false))
    }

    /// Encrypted DNS's servers and strictness, or `None` while it is off.
    /// On with no server at all is still on, and every query fails until
    /// one is named: off has to be chosen, never fallen into.
    pub fn read(&self) -> Option<Encrypted> {
        if self.overridden() {
            return None;
        }
        let own = fs::read_to_string(&self.own).unwrap_or_default();
        let default = fs::read_to_string(&self.default).unwrap_or_default();
        let strict = match choice(&own).or(choice(&default)).unwrap_or(Mode::Off) {
            Mode::Off => return None,
            Mode::On => false,
            Mode::Strict => true,
        };
        let listed: String = lines(&own)
            .filter(|line| Mode::from_word(line).is_none())
            .collect::<Vec<_>>()
            .join("\n");
        let mut servers = encrypted::parse(&listed);
        if servers.is_empty() {
            servers = encrypted::parse(&fs::read_to_string(&self.servers).unwrap_or_default());
        }
        if servers.is_empty() {
            warn!("encrypted DNS is on with no server to ask; every query fails");
        }
        Some(Encrypted { servers, strict })
    }

    /// The person's switch set to `mode`, keeping any servers of their
    /// own below it.
    pub fn set(&self, mode: Mode) -> io::Result<()> {
        let own = fs::read_to_string(&self.own).unwrap_or_default();
        let mut text = format!("{}\n", mode.word());
        for line in lines(&own).filter(|line| Mode::from_word(line).is_none()) {
            text.push_str(line);
            text.push('\n');
        }
        // Whole or not at all, for the forwarder reading it.
        let new = self.own.with_extension("new");
        fs::write(&new, text)?;
        fs::rename(&new, &self.own)
    }
}

#[cfg(test)]
mod tests;
