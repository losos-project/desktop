//! The tokens a computer has, a file for each day.

use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf};

use miette::{IntoDiagnostic, Result, ensure};
use time::Date;

use crate::{Batch, Key, Service};

/// The folder the tokens are in.
pub struct Tokens {
    folder: PathBuf,
}

impl Tokens {
    /// The tokens in `folder`, which need not exist.
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Delete them all.
    ///
    /// # Errors
    /// When the folder is there and cannot be deleted.
    pub fn clear(&self) -> Result<()> {
        if self.folder.exists() {
            fs::remove_dir_all(&self.folder).into_diagnostic()?;
        }
        Ok(())
    }

    /// Send today's `PING`, or else get tokens if few are left. Never both,
    /// which would tell the service that one computer did both.
    ///
    /// # Errors
    /// When the service does not answer as it should; the next run tries again.
    pub fn step(&self, today: Date, key: &Key, service: &impl Service) -> Result<()> {
        let days = self.days()?;
        // A date is written so that text sorts as time does.
        let now = today.to_string();
        for past in days.iter().filter(|day| **day < now) {
            fs::remove_file(self.folder.join(past)).into_diagnostic()?;
        }
        if days.contains(&now) {
            return self.ping(&now, service);
        }
        if days.iter().filter(|day| **day > now).count() > 3 {
            return Ok(());
        }
        let batch = Batch::after(today, key)?;
        let answer = service.sign(&batch.blinded())?;
        self.keep(batch.signed(&answer)?)
    }

    fn ping(&self, day: &str, service: &impl Service) -> Result<()> {
        let file = self.folder.join(day);
        let token = fs::read_to_string(&file).into_diagnostic()?;
        let answer = service.ping(&token)?;
        ensure!(answer == b"PONG", "the service did not say PONG");
        fs::remove_file(file).into_diagnostic()
    }

    fn keep(&self, tokens: Vec<(Date, String)>) -> Result<()> {
        let mut private = fs::DirBuilder::new();
        private.recursive(true).mode(0o700);
        private.create(&self.folder).into_diagnostic()?;
        for (day, token) in tokens {
            fs::write(self.folder.join(day.to_string()), token).into_diagnostic()?;
        }
        Ok(())
    }

    fn days(&self) -> Result<Vec<String>> {
        if !self.folder.exists() {
            return Ok(Vec::new());
        }
        let files = fs::read_dir(&self.folder).into_diagnostic()?;
        let names = files.map(|file| Ok(file?.file_name().to_string_lossy().into_owned()));
        names.collect::<std::io::Result<_>>().into_diagnostic()
    }
}

#[cfg(test)]
mod tests;
