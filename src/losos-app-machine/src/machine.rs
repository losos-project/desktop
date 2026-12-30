//! One app's machine, from the host's side.

use std::io::IsTerminal;
use std::process::{Command, ExitStatus};

use miette::{Context, IntoDiagnostic, Result};

use crate::background::Background;
use crate::bus::Bus;
use crate::card::Card;
use crate::hold::Hold;
use crate::instance::Instance;
use crate::names::AppId;
use crate::permissions::Permissions;
use crate::person::Person;
use crate::port::Port;
use crate::root::Root;
use crate::secrets::Secrets;
use crate::size::Size;
use crate::tool::{Tool, Tools};
use crate::walls::Walls;
use crate::windows::Windows;

/// A libkrun machine for one run of one app: a container of rootless
/// Podman's whose runtime, crun, starts the container's first program as
/// the first program of a machine. It has no disk image and no daemon. Its
/// files are the host's, each folder passed through at the host's path.
#[derive(Debug)]
pub struct Machine<'a> {
    tools: &'a Tools,
    person: &'a Person,
    app: &'a AppId,
    permissions: &'a Permissions,
    /// Whether nobody has asked for the app yet ([`Hold`]).
    ready: bool,
}

impl<'a> Machine<'a> {
    pub fn new(
        tools: &'a Tools,
        person: &'a Person,
        app: &'a AppId,
        permissions: &'a Permissions,
    ) -> Self {
        Self {
            tools,
            person,
            app,
            permissions,
            ready: false,
        }
    }

    pub fn kept_waiting(self, ready: bool) -> Self {
        Self { ready, ..self }
    }

    pub(crate) fn person(&self) -> &'a Person {
        self.person
    }

    pub(crate) fn app(&self) -> &'a AppId {
        self.app
    }

    /// Runs `flatpak run <arguments>` in a machine, to the app's end.
    pub fn run(&self, arguments: &[String]) -> Result<ExitStatus> {
        let permissions = self.permissions;
        let instance = Instance::create(self.person, self.app)?;
        instance.tell_portals(self.app, permissions)?;
        let card = permissions.graphics().then(Card::find).flatten();
        let mut background = Background::default();
        let mut ports = vec![Port::Bus];
        let bus = Bus::start(self.tools, self.person, &instance, self.app, permissions)?;
        background.add(bus, instance.socket(Port::Bus));
        if let Some(windows) = Windows::start(self.tools, &instance, self.app)? {
            background.add(windows, instance.socket(Port::Windows));
            ports.push(Port::Windows);
        }
        // It asks over the bus above, and only once the machine asks it.
        let secrets = Secrets {
            bus: instance.socket(Port::Bus),
        };
        secrets.serve(&instance.socket(Port::Secret))?;
        ports.push(Port::Secret);
        let sound = self.person.sound();
        if permissions.sound() && sound.exists() {
            ports.push(Port::Sound);
        }
        let mut hold = None;
        if self.ready {
            hold = Some(Hold::new(self.person, self.app, &instance)?);
            ports.push(Port::Start);
        }
        let root = Root {
            folder: instance.root(),
            person: self.person,
        };
        root.build()?;
        background.ready()?;

        let network = permissions.network();
        let walls = Walls {
            tools: self.tools,
            network,
            card: card.is_some(),
            hold: hold.as_ref().map(Hold::pasta),
        };
        let mut podman = self.podman(walls, &ports);
        let has_card = card.is_some();
        if let Some(card) = card {
            card.describe(&instance.card())?;
            podman.args(card.options(&instance.card()));
        }
        for (host, inside, mode) in self.folders(&instance, &sound, &ports)? {
            let volume = format!("{}:{}:{mode}", host.display(), inside.display());
            podman.args(["--volume", &volume]);
        }
        let program = std::env::current_exe().into_diagnostic()?;
        let mut podman = podman
            .arg("--rootfs")
            .args([&root.folder, &program])
            .args(["guest", &format!("{}:{}", self.person.uid, self.person.gid)])
            .arg(Port::list(&ports))
            // Whether the app asks for the card or not.
            .args(has_card.then_some("--device=dri"))
            .args(arguments)
            .spawn()
            .into_diagnostic()
            .wrap_err("starting Podman")?;
        let hold = hold.map(|hold| hold.keep(network, None));
        let status = podman.wait().into_diagnostic();
        drop(hold);
        status
    }

    fn podman(&self, walls: Walls, ports: &[Port]) -> Command {
        let Size { cpus, mebibytes } = Size::for_an_app();
        let mut podman = self.tools.companion(Tool::Podman);
        podman
            .arg("--runtime")
            .arg(self.tools.path(Tool::Krun))
            .args(["run", "--rm", "--interactive", "--cgroups=disabled"])
            .args(["--log-driver", "none"])
            .args(walls.options())
            .args(["--annotation", &format!("krun.cpus={cpus}")])
            .args(["--annotation", &format!("krun.ram_mib={mebibytes}")])
            .args([
                "--annotation",
                &format!("krun.vsock_ports={}", Self::sockets(ports)),
            ])
            .arg("--env")
            .arg(format!(
                "LOSOS_APP_MACHINE_TOOLS={}",
                self.tools.folder().display()
            ))
            .args(["--env", &format!("LOSOS_APP_MACHINE_APP={}", self.app)])
            .args(["--env", &format!("HOME={}", self.person.home.display())])
            .arg("--env")
            .arg(format!("XDG_RUNTIME_DIR={}", self.person.runtime.display()));
        if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
            podman.arg("--tty");
        }
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if name == "LANG" || name == "LANGUAGE" || name == "TERM" || name.starts_with("LC_") || name.starts_with("TRIAL_") {
                podman.args(["--env", &name]);
            }
        }
        podman
    }
}
