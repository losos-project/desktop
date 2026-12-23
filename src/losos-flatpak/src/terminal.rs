//! The host's terminal: whether there is one, its size, and raw mode while
//! the machine's `flatpak` has it.

use std::io::{self, IsTerminal};

use rustix::termios::{OptionalActions, Termios, tcgetattr, tcgetwinsize, tcsetattr};

use crate::Size;

/// The terminal a person typed the command in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Terminal {
    /// What kind it is, `TERM`.
    pub kind: String,
}

impl Terminal {
    /// The terminal, if input and output are both one. With either sent
    /// elsewhere the command gets pipes, as `flatpak list | grep` expects.
    #[must_use]
    pub fn here() -> Option<Terminal> {
        (io::stdin().is_terminal() && io::stdout().is_terminal()).then(|| Terminal {
            kind: std::env::var("TERM").unwrap_or_else(|_| "dumb".to_owned()),
        })
    }

    /// Its size now.
    #[must_use]
    pub fn size() -> Option<Size> {
        tcgetwinsize(io::stdout()).ok().map(|size| Size {
            rows: size.ws_row,
            columns: size.ws_col,
        })
    }
}

/// Raw mode, until this is dropped: every key, Ctrl-C included, goes to the
/// machine, whose terminal makes of it what this one would have.
pub struct RawMode {
    before: Termios,
}

impl RawMode {
    /// Turns raw mode on.
    ///
    /// # Errors
    /// The terminal refuses.
    pub fn enter() -> io::Result<RawMode> {
        let before = tcgetattr(io::stdin())?;
        let mut raw = before.clone();
        raw.make_raw();
        tcsetattr(io::stdin(), OptionalActions::Now, &raw)?;
        Ok(RawMode { before })
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = tcsetattr(io::stdin(), OptionalActions::Now, &self.before);
    }
}
