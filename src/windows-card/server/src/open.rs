//! An app, started so that it draws with the card.

use std::io;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use windows_card_system::{App, Desktop, Libraries};

/// The app, by its name in Windows' `shell:AppsFolder`, or its program's path
/// where there is a file for it to open.
pub struct Open {
    app: String,
    file: Option<String>,
}

impl Open {
    /// # Errors
    /// If `app` or `file` cannot be the name of one.
    pub fn new(app: String, file: Option<String>) -> io::Result<Self> {
        let is_name = |name: &String| !name.contains('"') && !name.ends_with('\\');
        if !is_name(&app) || !file.iter().all(is_name) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self { app, file })
    }

    /// Has the app started by this program again, with the rights that a
    /// person's programs have: windows-app-server, which calls this, is an
    /// administrator.
    pub fn ask(&self) -> io::Result<()> {
        let program = std::env::current_exe()?;
        let file = self.file.as_ref();
        let file = file.map_or_else(String::new, |file| format!(" \"{file}\""));
        let command = format!("\"{}\" start \"{}\"{file}", program.display(), self.app);
        Desktop::find()?.run(&command)
    }

    /// Starts the app. What it starts itself draws with the card, too.
    pub fn start(&self) -> io::Result<()> {
        let libraries = Libraries::new()?;
        if libraries.prefer().is_err() || !Self::draws().unwrap_or(false) {
            Libraries::leave();
        }
        if let Some(file) = &self.file {
            return Command::new(&self.app).arg(file).spawn().map(drop);
        }
        App::new(&self.app).start().or_else(|_| {
            Command::new("explorer.exe")
                .arg(format!(r"shell:AppsFolder\{}", self.app))
                .spawn()
                .map(drop)
        })
    }

    /// An app that waits for a card that does not answer never opens, so
    /// that is asked aside, and not for long: the first time after Windows is
    /// set up takes ten seconds and more. It is a process of its own, as a
    /// driver that fails can end the one that it is in.
    fn draws() -> io::Result<bool> {
        let mut draws = Command::new(std::env::current_exe()?)
            .arg("draws")
            .spawn()?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(40) {
            if let Some(status) = draws.try_wait()? {
                return Ok(status.success());
            }
            thread::sleep(Duration::from_millis(20));
        }
        draws.kill()?;
        Ok(false)
    }
}
