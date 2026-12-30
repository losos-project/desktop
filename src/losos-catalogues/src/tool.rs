//! Running another program: `openssl`, `unzip` and `sqlite3`, which the
//! package puts in this one's PATH, and the guests' own commands.

use std::{
    ffi::OsStr,
    process::{Command, Stdio},
};

use crate::error::Error;

pub struct Tool(pub &'static str);

/// What a program that ran left behind.
pub struct Ran {
    pub ok: bool,
    pub output: Vec<u8>,
    pub errors: String,
}

impl Tool {
    pub fn run<S: AsRef<OsStr>>(&self, args: &[S]) -> Result<Ran, Error> {
        let done = Command::new(self.0)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Error::Tool(self.0, e.to_string()))?;
        Ok(Ran {
            ok: done.status.success(),
            output: done.stdout,
            errors: String::from_utf8_lossy(&done.stderr).trim().to_owned(),
        })
    }

    /// Its output, when it said it went well.
    pub fn output<S: AsRef<OsStr>>(&self, args: &[S]) -> Result<Vec<u8>, Error> {
        let ran = self.run(args)?;
        if ran.ok {
            Ok(ran.output)
        } else {
            Err(Error::Tool(self.0, ran.errors))
        }
    }
}
