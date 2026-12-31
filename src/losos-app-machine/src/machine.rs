//! One app's machine, from the host's side.

use std::process::ExitStatus;

use miette::{Context, IntoDiagnostic, Result};

use crate::background::Background;
use crate::bus::Bus;
use crate::card::Card;
use crate::downloaded::Downloaded;
use crate::hold::Hold;
use crate::instance::Instance;
use crate::names::AppId;
use crate::permissions::Permissions;
use crate::person::Person;
use crate::port::Port;
use crate::root::Root;
use crate::secrets::Secrets;
use crate::tool::Tools;
use crate::walls::Walls;
use crate::windows::Windows;

/// A libkrun machine for one run of one app, for what was downloaded: a container of rootless
/// Podman's whose runtime, crun, starts the container's first program as
/// the first program of a machine. It has no disk image and no daemon. Its
/// files are the host's, each folder passed through at the host's path.
#[derive(Debug)]
pub struct Machine<'a> {
    tools: &'a Tools,
    person: &'a Person,
    app: &'a AppId,
    permissions: &'a Permissions,
    downloaded: Downloaded,
    /// Whether nobody has asked for the app yet ([`Hold`]).
    ready: bool,
}

impl<'a> Machine<'a> {
    pub fn new(
        tools: &'a Tools,
        person: &'a Person,
        app: &'a AppId,
        permissions: &'a Permissions,
        downloaded: Downloaded,
    ) -> Self {
        Self {
            tools,
            person,
            app,
            permissions,
            downloaded,
            ready: false,
        }
    }

    /// Whether this computer can have one: libkrun has no emulation.
    pub fn possible() -> bool {
        let mut kvm = std::fs::OpenOptions::new();
        kvm.read(true).write(true).open("/dev/kvm").is_ok()
    }

    pub fn kept_waiting(self, ready: bool) -> Self {
        Self { ready, ..self }
    }

    pub(crate) fn tools(&self) -> &'a Tools {
        self.tools
    }

    pub(crate) fn permissions(&self) -> &'a Permissions {
        self.permissions
    }

    pub(crate) fn person(&self) -> &'a Person {
        self.person
    }

    pub(crate) fn downloaded(&self) -> Downloaded {
        self.downloaded
    }

    pub(crate) fn app(&self) -> &'a AppId {
        self.app
    }

    /// Runs `flatpak run <arguments>` in a machine, to the app's end.
    pub fn run(&self, arguments: &[String]) -> Result<ExitStatus> {
        let permissions = self.permissions;
        let instance = self.instance()?;
        let card = permissions.graphics().then(Card::find).flatten();
        let mut background = Background::default();
        let mut ports = self.beside(&instance, &mut background)?;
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
        for (host, inside, mode) in self.folders(&instance, &ports, arguments)? {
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

    /// A downloaded file's is not listed: the app's next start is neither to
    /// wait for it nor to end it.
    fn instance(&self) -> Result<Instance> {
        let instance = if self.downloaded.keeps_data() {
            Instance::create(self.person, self.app)?
        } else {
            Instance::unlisted(self.person)?
        };
        instance.tell_portals(self.app, self.permissions)?;
        Ok(instance)
    }

    /// Starts what the machine reaches of the desktop, and gives the ports.
    fn beside(&self, instance: &Instance, background: &mut Background) -> Result<Vec<Port>> {
        let mut ports = vec![Port::Bus];
        let bus = Bus::start(
            self.tools,
            self.person,
            instance,
            self.app,
            self.permissions,
            self.downloaded,
        )?;
        background.add(bus, instance.socket(Port::Bus));
        if let Some(windows) = Windows::start(self.tools, instance, self.app)? {
            background.add(windows, instance.socket(Port::Windows));
            ports.push(Port::Windows);
        }
        // Without its data an app has no passwords to unlock with a secret.
        if self.downloaded.keeps_data() {
            // It asks over the bus above, and only once the machine asks it.
            let secrets = Secrets {
                bus: instance.socket(Port::Bus),
            };
            secrets.serve(&instance.socket(Port::Secret))?;
            ports.push(Port::Secret);
        }
        if self.permissions.sound() && self.person.sound().exists() {
            ports.push(Port::Sound);
        }
        Ok(ports)
    }
}
