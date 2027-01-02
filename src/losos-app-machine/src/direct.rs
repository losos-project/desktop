//! One app under Flatpak's own sandbox, without a machine.

use std::io::Write;
use std::process::{Child, Command, ExitStatus, Stdio};

use miette::{Context, IntoDiagnostic, Result};

use crate::background::Background;
use crate::drawing::Drawing;
use crate::hold::Hold;
use crate::home::Home;
use crate::instance::Instance;
use crate::jit::Jit;
use crate::menus::Menus;
use crate::nearby::Nearby;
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
    tools: &'a Tools,
    person: &'a Person,
    request: &'a Request,
    permissions: &'a Permissions,
}

impl<'a> Direct<'a> {
    pub fn new(
        tools: &'a Tools,
        person: &'a Person,
        request: &'a Request,
        permissions: &'a Permissions,
    ) -> Self {
        Self {
            tools,
            person,
            request,
            permissions,
        }
    }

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
        let mut inside = door.accept(&mut program)?;
        let nearby = Nearby::take(&inside).into_diagnostic()?;
        background.ready()?;
        if network {
            Network::attach(self.tools, &instance, program.id())?;
        }
        let nearby = nearby.filter(|_| network).and_then(Nearby::join);
        let hold = if let Some(hold) = hold {
            Some(hold.keep(network, nearby))
        } else {
            if let Some(nearby) = nearby {
                nearby.answer();
            }
            None
        };
        inside.write_all(&[1]).into_diagnostic()?;
        let status = program.wait().into_diagnostic();
        // The app ends with this.
        drop(inside);
        drop(hold);
        status
    }

    /// Whether the person gave the app this computer's game pads, for good or
    /// for this run.
    fn pads(&self) -> bool {
        let typed = |option| self.request.has(option);
        self.permissions.pads() || typed("--device=all") || typed("--device=input")
    }

    /// `flatpak run` in new namespaces, where it waits until the door is
    /// open. The person has every right over those namespaces and no other.
    fn start(&self, instance: &Instance, ready: bool, x11: bool) -> Result<Child> {
        let jit = Jit::of(self.permissions, self.request);
        // Without machine code of its own, no app has such an engine.
        let menus = (jit == Jit::Allowed).then(|| Menus::of(self.permissions.location()));
        let menus = menus.flatten();
        let mut program = self.tools.command(Tool::Unshare);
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
            .arg(if self.pads() { "pads" } else { "none" })
            .arg(menus.as_ref().map_or("none".into(), Menus::settings))
            .arg("run")
            .args(self.permissions.limits(&self.request.app))
            .args(jit.options(self.permissions))
            .args(menus.map(|menus| menus.option(self.permissions)))
            .args(self.request.for_flatpak());
        let card = self.permissions.graphics() && Drawing::has_card();
        if !card && std::env::var_os(Drawing::variable()).is_none() {
            program.env(Drawing::variable(), Drawing::on_the_processor());
        }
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
    /// Names an app's launcher in the environment of its Flatpak, which
    /// Flatpak keeps, away from the app, and its portal calls us with.
    pub const fn launcher() -> &'static str {
        "LOSOS_APP_LAUNCHER"
    }

    /// `flatpak <arguments>` as the portal calls it, in the namespaces of
    /// the app that asked the portal: in the host's, the new sandbox would
    /// reach what the app itself cannot.
    pub fn command(
        tools: &Tools,
        person: &Person,
        request: &Request,
        arguments: &[String],
    ) -> Result<Command> {
        let launcher = std::env::var(Self::launcher()).unwrap_or_default();
        let running = Instance::running(person, &request.app).into_iter();
        let inside = running
            .filter(|run| run.to_string() == launcher)
            .find_map(|run| {
                let folder = Instance::folder_of(person, run);
                std::fs::read_to_string(folder.join("inside")).ok()
            });
        let Some(process) = inside else {
            miette::bail!("{} does not run here", request.app);
        };
        let mut command = tools.command(Tool::Nsenter);
        command
            .args(["--preserve-credentials", "--user"])
            .args(["--net", "--mount", "--ipc"])
            .arg(format!("--target={}", process.trim()))
            .arg("--")
            .arg(tools.path(Tool::Flatpak))
            .args(arguments)
            .stdin(Stdio::inherit());
        Ok(command)
    }
}
