//! The command line every server takes.

use std::net::SocketAddr;
use std::path::PathBuf;

use app_windows_protocol as protocol;

/// Where to listen and where the token is. Anything else is left for the
/// caller.
pub struct Options {
    pub listen: SocketAddr,
    pub token_file: PathBuf,
}

impl Options {
    /// Reads `--listen` and `--token-file`.
    ///
    /// # Errors
    ///
    /// Says what is wrong with an argument it does not understand.
    pub fn parse(args: &[String], default_token_file: PathBuf) -> Result<Options, String> {
        let mut options = Options {
            listen: SocketAddr::from(([0, 0, 0, 0], protocol::DEFAULT_PORT)),
            token_file: default_token_file,
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().cloned().ok_or(format!("{arg} needs a value"));
            match arg.as_str() {
                "--listen" => {
                    options.listen = value()?.parse().map_err(|e| format!("--listen: {e}"))?;
                }
                "--token-file" => options.token_file = value()?.into(),
                other => return Err(format!("unknown argument {other}")),
            }
        }
        Ok(options)
    }

    /// The secret in the token file, which is all that stands between
    /// anyone who can reach the port and the guest's desktop.
    ///
    /// # Errors
    ///
    /// When the file is missing or empty.
    pub fn token(&self) -> Result<String, String> {
        match std::fs::read_to_string(&self.token_file) {
            Ok(t) if !t.trim().is_empty() => Ok(t.trim().to_owned()),
            Ok(_) | Err(_) => Err(format!(
                "no token in {}; the installer writes one",
                self.token_file.display()
            )),
        }
    }
}
