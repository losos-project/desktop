//! An app of the Start menu, started so that it draws with the card.

use std::io;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use windows_card_system::{App, Desktop, Libraries};

/// The app, by its name in Windows' `shell:AppsFolder`.
pub struct Open(String);

impl Open {
    /// # Errors
    /// If `app` cannot be the name of one.
    pub fn new(app: String) -> io::Result<Self> {
        if app.contains('"') || app.ends_with('\\') {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self(app))
    }

    /// Has the app started by this program again, with the rights that a
    /// person's programs have: windows-app-server, which calls this, is an
    /// administrator.
    pub fn ask(&self) -> io::Result<()> {
        let program = std::env::current_exe()?;
        let command = format!("\"{}\" start \"{}\"", program.display(), self.0);
        Desktop::find()?.run(&command)
    }

    /// Starts the app. What it starts itself draws with the card, too.
    pub fn start(&self) -> io::Result<()> {
        let libraries = Libraries::new()?;
        if libraries.prefer().is_err() || !Self::draws().unwrap_or(false) {
            Libraries::leave();
        }
        App::new(&self.0).start().or_else(|_| {
            Command::new("explorer.exe")
                .arg(format!(r"shell:AppsFolder\{}", self.0))
                .spawn()
                .map(drop)
        })
    }

    /// An app that waits for a card that does not answer never opens, so
    /// that is asked aside, and not for long. It is a process of its own, as
    /// a driver that fails can end the one that it is in.
    fn draws() -> io::Result<bool> {
        let mut draws = Command::new(std::env::current_exe()?)
            .arg("draws")
            .spawn()?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if let Some(status) = draws.try_wait()? {
                return Ok(status.success());
            }
            thread::sleep(Duration::from_millis(20));
        }
        draws.kill()?;
        Ok(false)
    }
}
