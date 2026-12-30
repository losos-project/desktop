//! The namespaces an app has around Flatpak's own sandbox.

use std::ffi::CStr;
use std::io::{copy, sink};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode};

use miette::{Context, IntoDiagnostic, Result, bail};
use rustix::mount::{MountFlags, mount, mount_bind};

use crate::environment::Environment;
use crate::network::Network;
use crate::person::Person;
use crate::port::Port;
use crate::tool::{Tool, Tools};

/// The first program in them. It hides what Flatpak would let the app have
/// of the host's, gives up its rights and becomes `flatpak run`.
#[derive(Debug)]
pub struct Inside {
    tools: Tools,
    person: Person,
}

impl Inside {
    /// # Errors
    /// Without the folder of tools the package sets, or a person's folders.
    pub fn from_environment() -> Result<Self> {
        Ok(Self {
            tools: Tools::from_environment()?,
            person: Person::from_environment()?,
        })
    }

    /// `inside <folder> waits|opens x11|wayland <flatpak's arguments>`.
    ///
    /// # Errors
    /// When something cannot be hidden, or Flatpak does not start.
    pub fn main(&self, arguments: &[String]) -> Result<ExitCode> {
        let [folder, start, windows, flatpak @ ..] = arguments else {
            bail!("usage: losos-app-machine inside <folder> <start> <windows> <arguments>");
        };
        let folder = Path::new(folder);
        self.hide(folder)?;
        std::fs::write(folder.join("inside"), std::process::id().to_string()).into_diagnostic()?;
        Self::wait(&folder.join("door"))?;
        if start == "waits" {
            Self::wait(&folder.join("sockets").join(Port::Start.socket()))?;
        }
        let mut command = self.command(folder, windows == "x11")?;
        command
            .arg(self.tools.path(Tool::Flatpak))
            .args(flatpak)
            .env_clear()
            .envs(Environment::kept())
            // The programs beside xwayland-satellite, which waypipe starts.
            .env("PATH", self.tools.folder())
            .env("PULSE_SERVER", self.person.sound_address());
        Err(command.exec()).into_diagnostic()
    }

    /// Reads to the end of what the launcher has at `door`.
    fn wait(door: &Path) -> Result<()> {
        let waited = UnixStream::connect(door).and_then(|mut door| copy(&mut door, &mut sink()));
        waited
            .into_diagnostic()
            .wrap_err_with(|| format!("waiting at {}", door.display()))?;
        Ok(())
    }

    /// What starts `flatpak`: without the rights over the namespaces, and
    /// for an app that knows X11, beside an X server of its own. That one is
    /// waypipe's, whose windows the desktop knows as this app's.
    fn command(&self, folder: &Path, x11: bool) -> Result<Command> {
        let mut command = self.tools.companion(Tool::Setpriv);
        command.args(["--ambient-caps=-all", "--inh-caps=-all", "--"]);
        if x11 {
            command
                .arg(self.tools.path(Tool::Waypipe))
                .args(["--no-gpu", "--xwls", "--socket"])
                .arg(folder.join("sockets").join(Port::Windows.socket()))
                .args(["server", "--"])
                .arg(std::env::current_exe().into_diagnostic()?)
                .arg("beside-x11")
                .arg(folder)
                .arg(std::env::var_os("WAYLAND_DISPLAY").unwrap_or_default());
        }
        Ok(command)
    }

    /// `beside-x11 <folder> <the desktop's display> <program>`, which waypipe
    /// starts: the app's Wayland windows need not go through it.
    ///
    /// # Errors
    /// When the program does not start.
    pub fn beside_x11(arguments: &[String]) -> Result<ExitCode> {
        let [folder, wayland, program, rest @ ..] = arguments else {
            bail!("usage: losos-app-machine beside-x11 <folder> <display> <program>");
        };
        // For the app's other sandboxes (`Sibling`).
        let display = std::env::var("DISPLAY").into_diagnostic()?;
        std::fs::write(Path::new(folder).join("display"), display).into_diagnostic()?;
        let mut command = Command::new(program);
        Err(command.args(rest).env("WAYLAND_DISPLAY", wayland).exec()).into_diagnostic()
    }

    /// Nothing of this can be seen, or undone, outside the namespaces.
    fn hide(&self, folder: &Path) -> Result<()> {
        // Flatpak would have systemd move the app out of the unit that the
        // desktop has it in, which it freezes and measures.
        Self::empty(&self.person.runtime.join("systemd"), c"mode=0700")?;
        // The desktop's X server: its programs read each other's keys.
        Self::empty(Path::new("/tmp/.X11-unix"), c"mode=1777")?;
        // Flatpak hands over the sound cards with the sound server.
        Self::empty(Path::new("/dev/snd"), c"mode=0700")?;
        // Flatpak gives the app the names of the servers from here.
        let names = self.person.runtime.join(".flatpak-helper/monitor");
        std::fs::create_dir_all(&names).into_diagnostic()?;
        let own = Network::name(folder)?;
        Self::show(&own, &names)?;
        // Or from here, where nothing keeps that folder.
        let resolver = Path::new("/etc/resolv.conf");
        if resolver.exists() {
            Self::show(&own.join("resolv.conf"), resolver)?;
        }
        Ok(())
    }

    fn show(own: &Path, at: &Path) -> Result<()> {
        mount_bind(own, at)
            .into_diagnostic()
            .wrap_err_with(|| format!("mounting {}", at.display()))
    }

    fn empty(folder: &Path, mode: &CStr) -> Result<()> {
        if !folder.exists() {
            return Ok(());
        }
        let flags = MountFlags::NOSUID | MountFlags::NODEV;
        mount("tmpfs", folder, "tmpfs", flags, mode)
            .into_diagnostic()
            .wrap_err_with(|| format!("hiding {}", folder.display()))
    }
}
