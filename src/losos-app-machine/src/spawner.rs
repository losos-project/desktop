//! Flatpak's own portal, inside the machine.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use miette::{IntoDiagnostic, Result};

use crate::background::Background;
use crate::card::Card;
use crate::drawing::Drawing;
use crate::keeper::Keeper;
use crate::terminal::Terminal;
use crate::tool::{Reason, Tool, Tools};

/// What an app starts its own sandboxed programs with: Chromium its tabs,
/// GNOME's apps what reads a picture. They ask Flatpak's portal, which the
/// host would start on the host, so the machine has one, on a bus of its
/// own. The session bus sends those calls there, with their open files.
#[derive(Debug)]
pub struct Spawner {
    tools: Tools,
    /// The folder Flatpak shares with the app, at the same path in both.
    folder: PathBuf,
}

impl Spawner {
    /// # Errors
    /// Outside a machine, where the host does not name the app.
    pub fn from_environment() -> Result<Self> {
        let variable = |name: &str| {
            std::env::var(name)
                .ok()
                .into_diagnostic_or(&format!("{name} is not set"))
        };
        let app = variable("LOSOS_APP_MACHINE_APP")?;
        Ok(Self {
            tools: Tools::from_environment()?,
            folder: Path::new(&variable("XDG_RUNTIME_DIR")?)
                .join("app")
                .join(app),
        })
    }

    /// Runs the app under Flatpak, to the end of its last program, with the
    /// bus beside it. The bus starts the portal when the first one asks.
    ///
    /// # Errors
    /// When Flatpak does not start.
    pub fn main(&self, arguments: &[String]) -> Result<std::process::ExitCode> {
        let mut keeper = Keeper::new()?;
        match self.start_bus() {
            Ok(bus) => keeper.beside(bus),
            Err(error) => {
                tracing::warn!(%error, "the app cannot start sandboxed programs of its own");
            }
        }
        keeper.in_terminal(Terminal::of_the_launcher()?);
        let mut flatpak = self.tools.command(Tool::Flatpak);
        // The bus here is the host's proxy, which already keeps the app to
        // its part, and which refuses a second proxy's messages.
        flatpak
            .envs(
                Self::drawing(std::env::var_os(Card::GUEST).is_some())
                    .iter()
                    .copied(),
            )
            .args(["run", "--socket=session-bus"])
            .args(arguments);
        keeper.run(&mut flatpak)
    }

    /// How Mesa and GTK are to draw. An app's own settings win.
    fn drawing(card: bool) -> &'static [(&'static str, &'static str)] {
        if card {
            // The card takes Vulkan only, which Mesa's zink draws OpenGL
            // with. Windows cross to the host as pixels, not as buffers of
            // the card's, so Mesa hands them to waypipe that way.
            const {
                &[
                    (Drawing::variable(), "vulkan"),
                    ("MESA_LOADER_DRIVER_OVERRIDE", "zink"),
                    ("MESA_VK_WSI_DEBUG", "sw"),
                ]
            }
        } else {
            const { &[(Drawing::variable(), Drawing::on_the_processor())] }
        }
    }

    /// Its process number.
    fn start_bus(&self) -> Result<u32> {
        std::fs::create_dir_all(&self.folder).into_diagnostic()?;
        let bus = self
            .tools
            .command(Tool::PortalBus)
            .arg(format!("--address={}", self.address()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Out of reach of a Ctrl-C meant for the app.
            .process_group(0)
            .spawn()
            .into_diagnostic()?;
        let number = bus.id();
        let mut background = Background::default();
        background.add(bus, self.bus());
        background.ready()?;
        // It outlives this program, and ends with the machine.
        std::mem::forget(background);
        Ok(number)
    }

    fn address(&self) -> String {
        format!("unix:path={}", self.bus().display())
    }

    fn bus(&self) -> PathBuf {
        self.folder.join("portal-bus")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bus_is_where_the_app_can_see() {
        let folder = "/run/user/1000/app/org.gimp.GIMP";
        let spawner = Spawner {
            tools: Tools::at("/nix/store/tools/bin"),
            folder: folder.into(),
        };
        assert_eq!(spawner.address(), format!("unix:path={folder}/portal-bus"));
    }
}
