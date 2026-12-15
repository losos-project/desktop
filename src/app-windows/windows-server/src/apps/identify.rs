//! Which app a window belongs to, and starting one.

use std::process::Command;

use windows_capture::window::Window;

use super::Apps;

impl Apps {
    /// Starts an app as the Start menu would.
    ///
    /// # Errors
    ///
    /// When there is no such app or Windows cannot start it.
    pub fn launch(&self, id: &str) -> Result<(), String> {
        let apps = self.table();
        let app = apps
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| format!("no app {id}"))?;
        Command::new("explorer.exe")
            .arg(format!("shell:AppsFolder\\{}", app.target))
            .spawn()
            .map(drop)
            .map_err(|e| format!("Windows could not start {}: {e}", app.name))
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
        if let Some(app) = apps.iter().find(|a| a.exe.as_deref() == Some(&process)) {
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
