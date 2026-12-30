//! The first program in a machine.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use miette::{Context, IntoDiagnostic, Result, bail};
use rustix::mount::{MountFlags, mount, mount_bind};
use vsock::{VsockAddr, VsockStream};

use crate::bridge::Bridge;
use crate::folders::Place;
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
        Self::trial();
        self.bridge(&ports)?;
        if ports.contains(&Port::Start) {
            Self::wait()?;
        }
        let status = self
            .app(&ports, uid, gid)?
            .args(run)
            .status()
            .into_diagnostic()
            .wrap_err("starting the app")?;
        Ok(status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from))
    }

    fn trial() {
        let read = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        if let Some(ahead) = read("TRIAL_AHEAD") {
            for bdi in std::fs::read_dir("/sys/class/bdi").into_iter().flatten().flatten() {
                let file = bdi.path().join("read_ahead_kb");
                let was = std::fs::read_to_string(&file).unwrap_or_default();
                let done = std::fs::write(&file, &ahead);
                eprintln!("trial: {} was {} {done:?}", file.display(), was.trim());
            }
        }
        if let Some(after) = read("TRIAL_DROP").and_then(|ms| ms.parse().ok()) {
            let what = read("TRIAL_WHAT").unwrap_or_else(|| "1".into());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(after));
                let done = std::fs::write("/proc/sys/vm/drop_caches", &what);
                let packed = std::fs::write("/proc/sys/vm/compact_memory", "1");
                eprintln!("trial: dropped {done:?} {packed:?}");
            });
        }
        if read("TRIAL_BOOT").is_some() {
            use std::os::unix::fs::OpenOptionsExt;
            let kernel = std::fs::OpenOptions::new().read(true).custom_flags(2048).open("/dev/kmsg");
            if let Ok(mut kernel) = kernel {
                let mut line = vec![0; 8192];
                while let Ok(n) = std::io::Read::read(&mut kernel, &mut line) {
                    let said = String::from_utf8_lossy(&line[..n]).into_owned();
                    if ["emory", "able", "eporting", "alloon", "command line"].iter().any(|w| said.contains(w)) {
                        eprintln!("trial: kernel {}", said.lines().next().unwrap_or_default());
                    }
                }
            }
        }
        if read("TRIAL_SAY").is_some() {
            std::thread::spawn(|| {
                for _ in 0..5 {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    let memory = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
                    let line: Vec<_> = memory
                        .lines()
                        .filter(|l| ["MemTotal", "MemFree", "Cached", "AnonPages", "Mapped", "Slab", "Shmem:"].iter().any(|n| l.starts_with(n)))
                        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
                        .collect();
                    eprintln!("trial: {}", line.join(", "));
                }
            });
        }
    }

    /// Until the host holds the network, for an app nobody has asked for.
    fn wait() -> Result<()> {
        let host = VsockAddr::new(vsock::VMADDR_CID_HOST, Port::Start.number());
        let mut start = VsockStream::connect(&host).into_diagnostic()?;
        let told = std::io::copy(&mut start, &mut std::io::sink());
        told.into_diagnostic().wrap_err("waiting to start")?;
        Ok(())
    }

    /// Memory for what need not outlive the machine, and the documents the
    /// person gave the app where the portal says they are. By system calls:
    /// a program takes long to start here, and `mount` would five times.
    fn mount(&self) -> Result<()> {
        for (folder, mode) in [
            (Path::new("/tmp"), c"mode=1777"),
            (Path::new("/var/tmp"), c"mode=1777"),
            (Path::new("/dev/shm"), c"mode=1777"),
            (&self.runtime, c"mode=0700"),
        ] {
            Self::make_folder(folder)?;
            mount("tmpfs", folder, "tmpfs", MountFlags::empty(), mode)
                .into_diagnostic()
                .wrap_err_with(|| format!("mounting {}", folder.display()))?;
        }
        let documents = Path::new(Place::Documents.path());
        if let Some(app) = std::env::var_os("LOSOS_APP_MACHINE_APP").filter(|_| documents.exists())
        {
            let folder = self.runtime.join("doc/by-app").join(app);
            Self::make_folder(&folder)?;
            mount_bind(documents, &folder)
                .into_diagnostic()
                .wrap_err("mounting the documents")?;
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
                // The bridge of the bus asks for it.
                Port::Windows | Port::Secret | Port::Start => continue,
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

    /// `flatpak run` as the person, by [`crate::Spawner::main`]. A user namespace maps their number onto
    /// root's, whom every file here belongs to: outside the machine, both
    /// are the person.
    fn app(&self, ports: &[Port], uid: &str, gid: &str) -> Result<Command> {
        let person = [
            self.tools.path(Tool::Unshare),
            "--user".into(),
            format!("--map-user={uid}").into(),
            format!("--map-group={gid}").into(),
            std::env::current_exe().into_diagnostic()?,
            "app".into(),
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
        // The host's drivers, for the card's side there. An app has its own.
        command.env_remove("VK_DRIVER_FILES").env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/bus", self.runtime.display()),
        );
        Ok(command)
    }
}
