//! One app under Flatpak's own sandbox, without a machine.

use std::process::{Child, Command, ExitStatus, Stdio};

use miette::{Context, IntoDiagnostic, Result};

use crate::background::Background;
use crate::hold::Hold;
use crate::home::Home;
use crate::instance::Instance;
use crate::network::Network;
use crate::permissions::Permissions;
use crate::person::Person;
use crate::port::Port;
use crate::request::Request;
use crate::tool::{Tool, Tools};
use crate::windows::Windows;

/// One run of one app by Flatpak's own `flatpak run`, which has the app's
/// permissions less what [`Permissions::limits`] takes. Around it are
/// namespaces of its own, which [`crate::Inside`] furnishes: a network that
/// does not lead to this computer, and no X server but the app's.
#[derive(Debug)]
pub struct Direct<'a> {
    pub tools: &'a Tools,
    pub person: &'a Person,
    pub request: &'a Request,
    pub permissions: &'a Permissions,
}

impl Direct<'_> {
    /// Runs the app, to its end.
    pub fn run(&self) -> Result<ExitStatus> {
        let app = &self.request.app;
        let instance = Instance::create(self.person, app)?;
        Home::of(self.person, app).bring()?;
        let network = self.permissions.network() || self.request.has("--share=network");
        let door = Network::listen(&instance)?;
        let mut background = Background::default();
        let x11 = self.permissions.x11() || self.request.has("--socket=x11");
        let windows = x11.then(|| Windows::start(self.tools, &instance, app));
        let windows = windows.transpose()?.flatten();
        let x11 = windows.is_some();
        if let Some(windows) = windows {
            background.add(windows, instance.socket(Port::Windows));
        }
        let hold = self
            .request
            .ready()
            .then(|| Hold::new(self.person, app, &instance));
        let hold = hold.transpose()?;
        let mut program = self.start(&instance, hold.is_some(), x11)?;
        let inside = door.accept(&mut program)?;
        background.ready()?;
        if network {
            Network::attach(self.tools, &instance, program.id())?;
        }
        let hold = hold.map(|hold| hold.keep(network));
        // It reads to the end of this.
        drop(inside);
        let status = program.wait().into_diagnostic();
        drop(hold);
        status
    }

    /// `flatpak run` in new namespaces, where it waits until the door is
    /// open. The person has every right over those namespaces and no other.
    fn start(&self, instance: &Instance, ready: bool, x11: bool) -> Result<Child> {
        let mut program = self.tools.companion(Tool::Unshare);
        program
            .args(["--user", "--keep-caps", "--net", "--mount", "--ipc"])
            // The document portal may mount its folder later than this.
            .args(["--propagation", "slave"])
            .arg(format!("--map-user={}", self.person.uid))
            .arg(format!("--map-group={}", self.person.gid))
            .arg("--")
            .arg(std::env::current_exe().into_diagnostic()?)
            .arg("inside")
            .arg(instance.folder())
            .arg(if ready { "waits" } else { "opens" })
            .arg(if x11 { "x11" } else { "wayland" })
            // What it starts ends with it.
            .args(["run", "--die-with-parent"])
            .args(self.permissions.limits())
            .args(self.request.for_flatpak());
        program
            .spawn()
            .into_diagnostic()
            .wrap_err("starting the app")
    }
}

/// Another sandbox of an app that runs, for the host's Flatpak portal.
/// Chromium has its tabs in such, and GNOME's apps what reads pictures.
#[derive(Debug)]
pub struct Sibling;

impl Sibling {
    /// `flatpak <arguments>` as the portal calls it, in the namespaces of
    /// the app that asked the portal: in the host's, the new sandbox would
    /// reach what the app itself cannot. The app is named in the arguments,
    /// by the portal and not by the app.
    pub fn command(tools: &Tools, person: &Person, arguments: &[String]) -> Result<Command> {
        let request = Request::parse(arguments.get(1..).unwrap_or_default())?;
        let running = Instance::running(person, &request.app);
        let inside = running.into_iter().rev().find_map(|launcher| {
            let folder = Instance::folder_of(person, launcher);
            let process = std::fs::read_to_string(folder.join("inside")).ok()?;
            Some((folder, process))
        });
        let Some((folder, process)) = inside else {
            miette::bail!("{} does not run here", request.app);
        };
        let mut command = tools.command(Tool::Nsenter);
        command
            .args([
                "--preserve-credentials",
                "--user",
                "--net",
                "--mount",
                "--ipc",
            ])
            .arg(format!("--target={}", process.trim()))
            .arg("--")
            .arg(tools.path(Tool::Flatpak))
            .args(arguments)
            .env("PULSE_SERVER", person.sound_address())
            .env_remove("DISPLAY")
            .stdin(Stdio::inherit());
        if let Ok(display) = std::fs::read_to_string(folder.join("display")) {
            command.env("DISPLAY", display);
        }
        Ok(command)
    }
}
