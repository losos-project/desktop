//! The programs this one runs, all from one folder of the package's.

use std::path::PathBuf;
use std::process::Command;

use miette::{Context, IntoDiagnostic, Result};

/// A program in the folder.
#[derive(Clone, Copy, Debug)]
pub enum Tool {
    Bubblewrap,
    BusProxy,
    Flatpak,
    Krun,
    Nsenter,
    Pasta,
    Podman,
    PortalBus,
    Setpriv,
    Unshare,
    Waypipe,
}

impl Tool {
    const fn name(self) -> &'static str {
        match self {
            Self::Bubblewrap => "bwrap",
            Self::BusProxy => "xdg-dbus-proxy",
            Self::Flatpak => "flatpak",
            Self::Krun => "krun",
            Self::Nsenter => "nsenter",
            Self::Pasta => "pasta",
            Self::Podman => "podman",
            Self::PortalBus => "flatpak-portal-bus",
            Self::Setpriv => "setpriv",
            Self::Unshare => "unshare",
            Self::Waypipe => "waypipe",
        }
    }
}

/// The folder, which `LOSOS_APP_MACHINE_TOOLS` names. It is in the Nix
/// store, which the machine sees too, so it is the same on both sides.
#[derive(Clone, Debug)]
pub struct Tools(PathBuf);

impl Tools {
    pub fn from_environment() -> Result<Self> {
        std::env::var_os("LOSOS_APP_MACHINE_TOOLS")
            .map(|folder| Self(folder.into()))
            .into_diagnostic_or("LOSOS_APP_MACHINE_TOOLS does not name the folder of tools")
    }

    #[cfg(test)]
    pub fn at(folder: &str) -> Self {
        Self(folder.into())
    }

    pub fn folder(&self) -> &std::path::Path {
        &self.0
    }

    pub fn path(&self, tool: Tool) -> PathBuf {
        self.0.join(tool.name())
    }

    /// The seccomp profile of a machine, beside the programs
    /// (nixos/pkgs/app-machine-system-calls.nix).
    pub fn system_calls(&self) -> PathBuf {
        self.0
            .with_file_name("share/losos-app-machine/system-calls.json")
    }

    /// What gives an app on Firefox's engine its menus in the top bar
    /// (nixos/pkgs/app-menus.nix).
    pub fn menus(&self) -> PathBuf {
        self.0.with_file_name("share/losos-app-machine/menus")
    }

    pub fn command(&self, tool: Tool) -> Command {
        Command::new(self.path(tool))
    }

    /// The same, asked to end when this program does, whatever ends it: a
    /// signal, even one that leaves no time to stop what it started.
    pub fn companion(&self, tool: Tool) -> Command {
        let mut command = self.command(Tool::Setpriv);
        command.args(["--pdeathsig", "TERM"]).arg(self.path(tool));
        command
    }

    /// Starts what follows without the rights over the namespaces. It gets
    /// `signal` when what started it ends.
    pub fn without_rights(&self, signal: &str) -> Command {
        let mut command = self.command(Tool::Setpriv);
        command.args(["--pdeathsig", signal]);
        command.args(["--ambient-caps=-all", "--inh-caps=-all", "--"]);
        command
    }

    /// Runs `tool` with `arguments` to its end, giving what it printed.
    pub fn output(&self, tool: Tool, arguments: &[&str]) -> Result<String> {
        let name = tool.name();
        let output = self
            .command(tool)
            .args(arguments)
            .stderr(std::process::Stdio::inherit())
            .output()
            .into_diagnostic()
            .wrap_err_with(|| format!("running {name}"))?;
        if !output.status.success() {
            miette::bail!("{name} {}: {}", arguments.join(" "), output.status);
        }
        String::from_utf8(output.stdout).into_diagnostic()
    }
}

/// An `Option` as a result with a reason, as `ok_or_else` with miette is.
pub trait Reason<T> {
    fn into_diagnostic_or(self, reason: &str) -> Result<T>;
}

impl<T> Reason<T> for Option<T> {
    fn into_diagnostic_or(self, reason: &str) -> Result<T> {
        self.ok_or_else(|| miette::miette!("{reason}"))
    }
}
