//! `PureDarwin`, as the PC's app windows know it.

use std::process::Command;

use app_windows_machine::{Guest, Waypipe};
use app_windows_protocol::AppInfo;

use crate::apps::Apps;

/// The system this runs in.
pub struct PureDarwin;

impl Guest for PureDarwin {
    fn name() -> String {
        "PureDarwin".to_owned()
    }

    fn apps() -> Vec<AppInfo> {
        Apps::installed().listed()
    }

    fn app(id: &str, file: Option<&str>, waypipe: &Waypipe) -> Result<Command, String> {
        let apps = Apps::installed();
        let app = apps
            .find(id)
            .ok_or_else(|| format!("PureDarwin has no app {id}"))?;
        let folder = Apps::runtime_folder().map_err(|why| why.to_string())?;
        // It is beside this program.
        let mut command = waypipe.run("/usr/local/libexec/losos/waypipe", &[]);
        command
            .arg(app.program())
            .args(file)
            .env("XDG_RUNTIME_DIR", folder);
        Ok(command)
    }
}
