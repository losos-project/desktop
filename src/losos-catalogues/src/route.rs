//! How this program connects: directly, or through Tor when the person chose
//! that (docs/store.md, "Through Tor").

use std::{fmt, path::Path};

/// Never one while the other was chosen: with Tor chosen and not running,
/// nothing is reached at all.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Route {
    Direct,
    /// Tor's SOCKS port, which looks names up at the far end too.
    Tor,
    /// Schizo mode sends everything through Tor already, and Tor inside Tor
    /// is slower and no safer.
    Schizo,
}

impl Route {
    /// What the files say that `losos-store-tor` and `losos-schizo` leave.
    pub fn chosen() -> Self {
        Self::from_files(
            Path::new("/var/lib/losos/schizo"),
            Path::new("/var/lib/losos/store-tor"),
        )
    }

    pub fn from_files(schizo: &Path, store: &Path) -> Self {
        if schizo.exists() {
            Self::Schizo
        } else if store.exists() {
            Self::Tor
        } else {
            Self::Direct
        }
    }

    /// The proxy to connect through. `losos-store-tor.service` listens there.
    pub fn proxy(self) -> Option<&'static str> {
        match self {
            Self::Tor => Some("socks5h://127.0.0.1:9052"),
            Self::Direct | Self::Schizo => None,
        }
    }

    /// Whether servers see a Tor exit, so that a refusal can say so.
    pub fn is_tor(self) -> bool {
        self != Self::Direct
    }
}

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Direct => "direct",
            Self::Tor => "tor",
            Self::Schizo => "schizo",
        })
    }
}
