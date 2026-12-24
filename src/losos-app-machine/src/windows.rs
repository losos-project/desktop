//! The app's windows on the desktop.

use std::process::{Child, Stdio};

use miette::{Context, IntoDiagnostic, Result};

use crate::instance::Instance;
use crate::names::AppId;
use crate::port::Port;
use crate::tool::{Tool, Tools};

/// `waypipe client` on the host, which turns what the machine draws back
/// into Wayland windows. It asks the compositor for a socket of the app's
/// own (`wp_security_context_v1`), so the desktop knows the windows as that
/// app's and keeps from them what it keeps from any sandboxed app.
pub struct Windows;

impl Windows {
    /// None without a desktop to show them on, as for a unit that starts
    /// before one.
    pub fn start(tools: &Tools, instance: &Instance, app: &AppId) -> Result<Option<Child>> {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return Ok(None);
        }
        tools
            .companion(Tool::Waypipe)
            .args(["--no-gpu", "--secctx", app.as_str(), "--socket"])
            .arg(instance.socket(Port::Windows))
            .arg("client")
            .stdin(Stdio::null())
            .spawn()
            .into_diagnostic()
            .wrap_err("starting waypipe")
            .map(Some)
    }
}
