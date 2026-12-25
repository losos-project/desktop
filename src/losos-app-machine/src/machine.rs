//! One app's machine, from the host's side.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use miette::{Context, IntoDiagnostic, Result};

use crate::background::Background;
use crate::bus::Bus;
use crate::instance::Instance;
use crate::names::AppId;
use crate::permissions::Permissions;
use crate::person::Person;
use crate::port::Port;
use crate::root::Root;
use crate::secrets::Secrets;
use crate::size::Size;
use crate::spawner::Spawner;
use crate::tool::{Tool, Tools};
use crate::walls::Walls;
use crate::windows::Windows;

/// A libkrun machine for one run of one app: a container of rootless
/// Podman's whose runtime, crun, starts the container's first program as
/// the first program of a machine. It has no disk image and no daemon. Its
/// files are the host's, each folder passed through at the host's path.
#[derive(Debug)]
pub struct Machine<'a> {
    pub tools: &'a Tools,
    pub person: &'a Person,
    pub app: &'a AppId,
}

/// Where the machine has what is not at the host's path.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// The app's folder of the document portal, until the guest mounts it.
    Documents,
    Sockets,
    Sound,
}

impl Place {
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Documents => "/losos/documents",
            Self::Sockets => "/losos/sockets",
            Self::Sound => "/losos/sound",
        }
    }
}

impl Machine<'_> {
    /// Runs `flatpak run <arguments>` in a machine, to the app's end.
    pub fn run(&self, arguments: &[String]) -> Result<ExitStatus> {
        let permissions = Permissions::of(self.tools, self.app)?;
        let instance = Instance::create(self.person, self.app, &permissions)?;
        let mut background = Background::default();
        let mut ports = vec![Port::Bus];
        let bus = Bus::start(self.tools, self.person, &instance, self.app, &permissions)?;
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
        let root = Root {
            folder: instance.root(),
            person: self.person,
        };
        root.build()?;
        background.ready()?;

        let mut podman = self.podman(&permissions, &ports);
        for (host, inside, mode) in self.folders(&instance, &sound, &ports)? {
            let volume = format!("{}:{}:{mode}", host.display(), inside.display());
            podman.args(["--volume", &volume]);
        }
        match Spawner::of_runtime(self.tools, self.app) {
            Ok(spawn) => {
                let spawn = format!("LOSOS_APP_MACHINE_SPAWN={}", spawn.display());
                podman.args(["--env", &spawn]);
            }
            Err(error) => tracing::warn!(%error, "the app's runtime is not found"),
        }
        let program = std::env::current_exe().into_diagnostic()?;
        podman
            .arg("--rootfs")
            .args([&root.folder, &program])
            .args(["guest", &format!("{}:{}", self.person.uid, self.person.gid)])
            .arg(Port::list(&ports))
            .args(arguments)
            .status()
            .into_diagnostic()
            .wrap_err("starting Podman")
    }

    fn podman(&self, permissions: &Permissions, ports: &[Port]) -> Command {
        let Size { cpus, mebibytes } = Size::for_an_app();
        let walls = Walls {
            tools: self.tools,
            network: permissions.network(),
        };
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
            if name == "LANG" || name == "LANGUAGE" || name == "TERM" || name.starts_with("LC_") {
                podman.args(["--env", &name]);
            }
        }
        podman
    }

    /// `krun.vsock_ports`: each port and its socket as the container sees it.
    fn sockets(ports: &[Port]) -> String {
        let socket = |port: &Port| match port {
            Port::Sound => format!("{}:{}", port.number(), Place::Sound.path()),
            _ => format!(
                "{}:{}/{}",
                port.number(),
                Place::Sockets.path(),
                port.socket()
            ),
        };
        ports.iter().map(socket).collect::<Vec<_>>().join(",")
    }

    /// Every folder of the host's the machine sees: the programs and the
    /// installed apps to read, and the app's own data and files.
    fn folders(
        &self,
        instance: &Instance,
        sound: &Path,
        ports: &[Port],
    ) -> Result<Vec<(PathBuf, PathBuf, &'static str)>> {
        let person = self.person;
        let data = person.data(self.app);
        let home = person.home_for(self.app);
        for folder in [&data, &home] {
            std::fs::create_dir_all(folder)
                .into_diagnostic()
                .wrap_err_with(|| format!("making {}", folder.display()))?;
        }
        let same = |path: PathBuf, mode| (path.clone(), path, mode);
        let mut folders = vec![
            same("/nix/store".into(), "ro"),
            (home, person.home.clone(), "rw"),
            same(data, "rw"),
            (instance.sockets(), Place::Sockets.path().into(), "ro"),
        ];
        for installation in ["/var/lib/flatpak".into(), person.installation()] {
            if installation.exists() {
                folders.push(same(installation, "ro"));
            }
        }
        let documents = person.runtime.join("doc/by-app").join(self.app.as_str());
        if documents.exists() {
            folders.push((documents, Place::Documents.path().into(), "rw"));
        }
        if ports.contains(&Port::Sound) {
            folders.push((sound.into(), Place::Sound.path().into(), "ro"));
        }
        Ok(folders)
    }
}
