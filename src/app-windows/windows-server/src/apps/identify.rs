//! Which app a window belongs to, and starting one.

use std::path::{Path, PathBuf};
use std::process::Command;

use windows_capture::window::Window;

use super::Apps;

impl Apps {
    /// Starts an app with a file. The Start menu takes none for it, so this
    /// goes to the program itself, which an app of the Store does not have.
    pub fn open_with(&self, id: &str, file: &Path) -> Result<(), String> {
        let apps = self.table();
        let app = apps
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| format!("no app {id}"))?;
        let path = app
            .path
            .as_ref()
            .ok_or_else(|| format!("{} opens no files from outside Windows", app.name))?;
        let file = file.to_str().ok_or("the file's name is no text")?;
        if Self::card_open(&[path, file]) {
            return Ok(());
        }
        Command::new(path)
            .arg(file)
            .spawn()
            .map(drop)
            .map_err(|e| format!("Windows could not start {}: {e}", app.name))
    }

    /// Starts an app as the Start menu would, through windows-card-server
    /// (docs/windows-graphics.md), which has it draw with the PC's card.
    ///
    /// # Errors
    /// When there is no such app or Windows cannot start it.
    pub fn launch(&self, id: &str) -> Result<(), String> {
        let apps = self.table();
        let app = apps
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| format!("no app {id}"))?;
        if Self::card_open(&[&app.target]) {
            return Ok(());
        }
        Command::new("explorer.exe")
            .arg(format!("shell:AppsFolder\\{}", app.target))
            .spawn()
            .map(drop)
            .map_err(|e| format!("Windows could not start {}: {e}", app.name))
    }

    /// Has windows-card-server start an app, if install-quiet.bat put it
    /// there and it can.
    fn card_open(words: &[&str]) -> bool {
        std::env::var_os("ProgramFiles").is_some_and(|programs| {
            let server = r"LosOS Graphics Card\windows-card-server.exe";
            Command::new(PathBuf::from(programs).join(server))
                .arg("open")
                .args(words)
                .status()
                .is_ok_and(|status| status.success())
        })
    }

    /// The id of the app a window belongs to: its entry in the Start menu,
    /// or the program's name where it has none.
    pub fn app_of(&self, window: u32, title: &str) -> Option<String> {
        let process = Self::process_of(window)?;
        let apps = self.table();
        if process == "applicationframehost.exe" {
            // Store apps share this frame; their window is titled as they are.
            let app = apps
                .iter()
                .find(|a| a.target.contains('!') && title.contains(&a.name))?;
            return Some(app.id.clone());
        }
        if let Some(app) = apps.iter().find(|a| a.exe().as_deref() == Some(&process)) {
            return Some(app.id.clone());
        }
        let stem = process.strip_suffix(".exe").unwrap_or(&process);
        Some(Self::sanitize(stem))
    }

    /// The name of the program a window's process runs, lower case.
    pub fn process_of(window: u32) -> Option<String> {
        let window = Window::from_raw_hwnd(usize::try_from(window).ok()? as *mut _);
        Some(window.process_name().ok()?.to_lowercase())
    }
}
