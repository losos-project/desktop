//! Parts of a file on a server, through curl, which knows the
//! person's proxy and certificates.

use std::{
    fs::File,
    path::Path,
    process::{Command, Stdio},
};

use losos_words::t;

/// A file on a server that hands out parts of it.
#[derive(Clone, Copy, Debug)]
pub struct Remote(&'static str);

impl Remote {
    #[must_use]
    pub const fn at(url: &'static str) -> Self {
        Self(url)
    }

    fn curl(self, range: &str) -> Command {
        let mut curl = Command::new("curl");
        curl.args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--proto", "=https,http", "--proto-redir", "=https"])
            .args([
                "--connect-timeout",
                "30",
                "--speed-limit",
                "1",
                "--speed-time",
                "60",
            ])
            .args(["--range", range, "--url", self.0])
            .stdin(Stdio::null());
        curl
    }

    /// The bytes of `range`, `first-last` or `-last ones`: `length` of them.
    ///
    /// # Errors
    /// If the server hands out anything else.
    pub fn read(self, range: &str, length: usize) -> Result<Vec<u8>, String> {
        let output = self
            .curl(range)
            .args(["--retry", "5", "--max-filesize", &length.to_string()])
            .stderr(Stdio::inherit())
            .output()
            .map_err(|error| format!("curl would not run: {error}"))?;
        if output.status.success() && output.stdout.len() == length {
            Ok(output.stdout)
        } else {
            Err(t!("The server did not answer").to_owned())
        }
    }

    /// Downloads `length` bytes from `start` on into `file`, on from what is
    /// there of them, until it got no further ten times.
    ///
    /// # Errors
    /// If it stopped, or `file` cannot be written.
    pub fn save(self, start: u64, length: u64, file: &Path) -> Result<(), String> {
        let have = || file.metadata().map_or(0, |file| file.len());
        let mut tries = 0_u64;
        let mut before = have();
        while before < length {
            let out = File::options()
                .create(true)
                .append(true)
                .open(file)
                .map_err(|error| error.to_string())?;
            let range = format!("{}-{}", start + before, start + length - 1);
            let status = self.curl(&range).stdout(out).status();
            let now = have();
            tries = if now > before { 0 } else { tries + 1 };
            before = now;
            if tries >= 10 || (now < length && Self::is_full(status.ok())) {
                return Err(t!("The download stopped. Trying again goes on from there.").to_owned());
            }
            if now < length {
                std::thread::sleep(std::time::Duration::from_secs(2 * tries + 1));
            }
        }
        Ok(())
    }

    /// curl's exit code for what it could not write: the disk is full.
    fn is_full(status: Option<std::process::ExitStatus>) -> bool {
        status.is_some_and(|status| status.code() == Some(23))
    }
}
