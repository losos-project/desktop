//! The first program in a machine.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use miette::{Context, IntoDiagnostic, Result, bail};

use crate::bridge::Bridge;
use crate::machine::Place;
use crate::port::Port;
use crate::tool::{Reason, Tool, Tools};

/// Prepares the machine for one app, runs it under Flatpak, and ends with
/// it, which ends the machine.
#[derive(Debug)]
pub struct Guest {
    tools: Tools,
    runtime: PathBuf,
}

impl Guest {
    /// # Errors
    /// Outside a machine, where the host sets neither variable.
    pub fn from_environment() -> Result<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR");
        Ok(Self {
            tools: Tools::from_environment()?,
            runtime: runtime
                .into_diagnostic_or("XDG_RUNTIME_DIR is not set")?
                .into(),
        })
    }

    /// `guest <uid>:<gid> <ports> <arguments of flatpak run>`.
    ///
    /// # Errors
    /// When the machine cannot be prepared, or the app cannot be started.
    pub fn main(&self, arguments: &[String]) -> Result<ExitCode> {
        let [user, ports, run @ ..] = arguments else {
            bail!("usage: losos-app-machine guest <uid>:<gid> <ports> <arguments>");
        };
        let (uid, gid) = user.split_once(':').into_diagnostic_or("no <uid>:<gid>")?;
        let ports = Port::listed(ports);
        self.mount()?;
        self.bridge(&ports)?;
        let status = self
            .app(&ports, uid, gid)
            .args(run)
            .status()
            .into_diagnostic()
            .wrap_err("starting the app")?;
        Ok(status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from))
    }

    /// Memory for what need not outlive the machine, and the documents the
    /// person gave the app where the portal says they are.
    fn mount(&self) -> Result<()> {
        for (folder, mode) in [
            (Path::new("/tmp"), "mode=1777"),
            (Path::new("/var/tmp"), "mode=1777"),
            (Path::new("/dev/shm"), "mode=1777"),
            (&self.runtime, "mode=0700"),
        ] {
            Self::make_folder(folder)?;
            self.mount_one(&["-t", "tmpfs", "-o", mode, "tmpfs"], folder)?;
        }
        let documents = Path::new(Place::Documents.path());
        if let Some(app) = std::env::var_os("LOSOS_APP_MACHINE_APP").filter(|_| documents.exists())
        {
            let folder = self.runtime.join("doc/by-app").join(app);
            Self::make_folder(&folder)?;
            self.mount_one(&["--bind", Place::Documents.path()], &folder)?;
        }
        Ok(())
    }

    fn mount_one(&self, arguments: &[&str], folder: &Path) -> Result<()> {
        let mount = self
            .tools
            .command(Tool::Mount)
            .args(arguments)
            .arg(folder)
            .status();
        if !mount.into_diagnostic()?.success() {
            bail!("cannot mount {}", folder.display());
        }
        Ok(())
    }

    fn make_folder(folder: &Path) -> Result<()> {
        std::fs::create_dir_all(folder)
            .into_diagnostic()
            .wrap_err_with(|| format!("making {}", folder.display()))
    }

    /// The bus and the sound server where programs look for them. Windows
    /// have waypipe, which speaks vsock itself.
    fn bridge(&self, ports: &[Port]) -> Result<()> {
        for &port in ports {
            let path = match port {
                Port::Windows => continue,
                Port::Bus => self.runtime.join("bus"),
                Port::Sound => self.runtime.join("pulse/native"),
            };
            if let Some(folder) = path.parent() {
                Self::make_folder(folder)?;
            }
            Bridge { port }.serve(&path)?;
        }
        Ok(())
    }

    /// `flatpak run` as the person. A user namespace maps their number onto
    /// root's, whom every file here belongs to: outside the machine, both
    /// are the person.
    fn app(&self, ports: &[Port], uid: &str, gid: &str) -> Command {
        let person = [
            self.tools.path(Tool::Unshare),
            "--user".into(),
            format!("--map-user={uid}").into(),
            format!("--map-group={gid}").into(),
            self.tools.path(Tool::Flatpak),
            "run".into(),
            // The bus here is the host's proxy, which already keeps the app
            // to its part, and which refuses a second proxy's messages.
            "--socket=session-bus".into(),
        ];
        let mut command;
        if ports.contains(&Port::Windows) {
            command = self.tools.command(Tool::Waypipe);
            // It starts xwayland-satellite, which it looks for on PATH, once
            // an app that only knows X11 connects.
            command
                .env("PATH", self.tools.folder())
                .args(["--no-gpu", "--xwls", "--vsock", "--socket"])
                .arg(format!(
                    "{}:{}",
                    vsock::VMADDR_CID_HOST,
                    Port::Windows.number()
                ))
                .args(["server", "--"])
                .args(person);
        } else {
            let [unshare, rest @ ..] = person;
            command = Command::new(unshare);
            command.args(rest);
        }
        command.env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/bus", self.runtime.display()),
        );
        command
    }
}
