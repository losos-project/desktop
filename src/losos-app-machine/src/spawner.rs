//! Flatpak's own portal, inside the machine.

use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use miette::{Context, IntoDiagnostic, Result};
use rustix::mount::mount_bind;

use crate::background::Background;
use crate::card::Card;
use crate::names::AppId;
use crate::tool::{Reason, Tool, Tools};

/// What an app starts its own sandboxed programs with: Chromium its tabs,
/// GNOME's apps what reads a picture. They ask Flatpak's portal, by the
/// runtime's `flatpak-spawn`. The host's would start them on the host, so
/// the machine has one, on a bus of its own that only that program uses.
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

    /// Where the runtime of `app` has its `flatpak-spawn`. The host asks:
    /// the machine has it at the same path, and Flatpak takes ten times as
    /// long to start there.
    pub(crate) fn of_runtime(tools: &Tools, app: &AppId) -> Result<PathBuf> {
        let info = |what: &str, of: &str| {
            let text = tools.output(Tool::Flatpak, &["info", what, "--", of]);
            text.map(|text| text.trim().to_owned())
        };
        let runtime = info("--show-runtime", app.as_str())?;
        Ok(Path::new(&info("--show-location", &runtime)?).join("files/bin/flatpak-spawn"))
    }

    /// Puts a script in the place of the runtime's `flatpak-spawn` that
    /// starts it with the machine's bus. A runtime without one is left be.
    ///
    /// # Errors
    /// When the host did not find the runtime, or a file cannot be written.
    pub fn install(&self) -> Result<()> {
        let program = std::env::var_os("LOSOS_APP_MACHINE_SPAWN")
            .into_diagnostic_or("LOSOS_APP_MACHINE_SPAWN is not set")?;
        let program = PathBuf::from(program);
        if !program.exists() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.folder).into_diagnostic()?;
        std::fs::copy(&program, self.program()).into_diagnostic()?;
        let script = self.folder.join("flatpak-spawn.sh");
        std::fs::write(&script, self.script()).into_diagnostic()?;
        std::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).into_diagnostic()?;
        mount_bind(&script, &program)
            .into_diagnostic()
            .wrap_err("mounting flatpak-spawn")
    }

    /// Runs the app under Flatpak in this process's place, with the bus
    /// beside it. The bus starts the portal when the first program asks.
    ///
    /// # Errors
    /// Always, when it returns: Flatpak did not start.
    pub fn main(&self, arguments: &[String]) -> Result<std::process::ExitCode> {
        if self.program().exists()
            && let Err(error) = self.start_bus()
        {
            tracing::warn!(%error, "the app cannot start sandboxed programs of its own");
        }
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
        Err(flatpak.exec()).into_diagnostic()
    }

    /// How Mesa and GTK are to draw. An app's own settings win.
    fn drawing(card: bool) -> &'static [(&'static str, &'static str)] {
        if card {
            // The card takes Vulkan only, which Mesa's zink draws OpenGL
            // with. Windows cross to the host as pixels, not as buffers of
            // the card's, so Mesa hands them to waypipe that way.
            &[
                ("GSK_RENDERER", "vulkan"),
                ("MESA_LOADER_DRIVER_OVERRIDE", "zink"),
                ("MESA_VK_WSI_DEBUG", "sw"),
            ]
        } else {
            // GTK would load Mesa and LLVM to find out that there is no
            // graphics card: half of what a window waits for.
            &[("GSK_RENDERER", "cairo")]
        }
    }

    fn start_bus(&self) -> Result<()> {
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
        let mut background = Background::default();
        background.add(bus, self.bus());
        background.ready()?;
        // It outlives this program, and ends with the machine.
        std::mem::forget(background);
        Ok(())
    }

    fn script(&self) -> String {
        format!(
            "#!/bin/sh\nDBUS_SESSION_BUS_ADDRESS={} exec {} \"$@\"\n",
            self.address(),
            self.program().display()
        )
    }

    fn address(&self) -> String {
        format!("unix:path={}", self.bus().display())
    }

    fn bus(&self) -> PathBuf {
        self.folder.join("portal-bus")
    }

    fn program(&self) -> PathBuf {
        self.folder.join("flatpak-spawn")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_names_what_the_app_can_see() {
        let folder = "/run/user/1000/app/org.gimp.GIMP";
        let spawner = Spawner {
            tools: Tools::at("/nix/store/tools/bin"),
            folder: folder.into(),
        };
        assert_eq!(
            spawner.script(),
            format!(
                "#!/bin/sh\nDBUS_SESSION_BUS_ADDRESS=unix:path={folder}/portal-bus exec {folder}/flatpak-spawn \"$@\"\n"
            )
        );
    }
}
