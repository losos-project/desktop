//! The namespaces an app has around Flatpak's own sandbox.

use std::ffi::CStr;
use std::io::{Read, copy, sink};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::ExitCode;

use miette::{Context, IntoDiagnostic, Result, bail};
use rustix::mount::{MountFlags, mount, mount_bind};
use rustix::process::setpgid;

use crate::direct::Sibling;
use crate::environment::Environment;
use crate::graft::Graft;
use crate::keeper::Keeper;
use crate::nearby::Nearby;
use crate::network::Network;
use crate::person::Person;
use crate::port::Port;
use crate::terminal::Terminal;
use crate::tool::{Tool, Tools};
use crate::x_server::XServer;

/// The first program in them. It hides what Flatpak would let the app have
/// of the host's, gives up its rights and stays until the app has ended.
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

    /// `inside <folder> waits|opens x11|wayland pads|none <settings>|none
    /// <flatpak's arguments>`. The settings are those of [`crate::menus`].
    ///
    /// # Errors
    /// When something cannot be hidden, or Flatpak does not start.
    pub fn main(&self, arguments: &[String]) -> Result<ExitCode> {
        let [folder, start, windows, devices, menus, flatpak @ ..] = arguments else {
            bail!(
                "usage: losos-app-machine inside <folder> <start> <windows> <devices> <menus> <arguments>"
            );
        };
        let folder = Path::new(folder);
        let mut keeper = Keeper::new()?;
        keeper.in_terminal(Terminal::of_the_launcher()?);
        // Ctrl-C is for the app and the launcher. This ends what they leave.
        setpgid(None, None).into_diagnostic()?;
        self.hide(folder)?;
        if devices != "pads" {
            Self::empty(Path::new("/dev/input"), c"mode=0755")?;
        }
        if menus != "none"
            && let Err(error) = Graft::put(&self.tools.menus(), Path::new(menus))
        {
            tracing::warn!("the app's menus stay in its window: {error:#}");
        }
        std::fs::write(folder.join("inside"), std::process::id().to_string()).into_diagnostic()?;
        let Some(launcher) = Self::knock(&folder.join("door"))? else {
            return Ok(ExitCode::FAILURE);
        };
        Keeper::ends_with(launcher);
        if start == "waits" {
            Self::wait(&folder.join("sockets").join(Port::Start.socket()))?;
        }
        let mut command = self.tools.without_rights("TERM");
        command
            .arg(self.tools.path(Tool::Flatpak))
            .args(flatpak)
            .env_clear()
            .envs(Environment::kept())
            .env("PULSE_SERVER", self.person.sound_address());
        if let Some(launcher) = folder.file_name() {
            command.env(Sibling::launcher(), launcher);
        }
        if windows == "x11" {
            let (server, display) = XServer::new(&self.tools, folder).start()?;
            command.env("DISPLAY", display);
            keeper.beside(server.id());
        }
        Keeper::give_up_rights()?;
        keeper.run(&mut command)
    }

    /// Hands over what hears the app ask for devices, and waits until the
    /// launcher opens. It holds the other end as long as it runs. None, when
    /// it ended instead: it says itself why.
    fn knock(door: &Path) -> Result<Option<UnixStream>> {
        let mut door = UnixStream::connect(door).into_diagnostic()?;
        Nearby::hand_over(&door).into_diagnostic()?;
        Ok(door.read_exact(&mut [0]).is_ok().then_some(door))
    }

    /// Reads to the end of what the launcher has at `door`.
    fn wait(door: &Path) -> Result<()> {
        let waited = UnixStream::connect(door).and_then(|mut door| copy(&mut door, &mut sink()));
        waited
            .into_diagnostic()
            .wrap_err_with(|| format!("waiting at {}", door.display()))?;
        Ok(())
    }

    /// Nothing of this can be seen, or undone, outside the namespaces.
    fn hide(&self, folder: &Path) -> Result<()> {
        // Flatpak would have systemd move the app out of the unit that the
        // desktop has it in, which it freezes and measures.
        Self::empty(&self.person.runtime.join("systemd"), c"mode=0700")?;
        // The desktop's X server: its programs read each other's keys.
        let sockets = Path::new(XServer::sockets());
        if sockets.exists() {
            Self::show(&XServer::own_sockets(folder)?, sockets)?;
        }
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

    pub(crate) fn show(own: &Path, at: &Path) -> Result<()> {
        mount_bind(own, at)
            .into_diagnostic()
            .wrap_err_with(|| format!("mounting {}", at.display()))
    }

    pub(crate) fn empty(folder: &Path, mode: &CStr) -> Result<()> {
        if !folder.exists() {
            return Ok(());
        }
        let flags = MountFlags::NOSUID | MountFlags::NODEV;
        mount("tmpfs", folder, "tmpfs", flags, mode)
            .into_diagnostic()
            .wrap_err_with(|| format!("hiding {}", folder.display()))
    }
}
