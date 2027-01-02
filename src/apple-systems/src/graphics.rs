//! The graphics host, which carries out on this computer's graphics card
//! what a system asks of Apple's with Metal (docs/apple-systems.md).

use std::{
    fs,
    io::{BufRead as _, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use losos_words::t;

use crate::{places::Places, system::System};

/// The graphics host of a system that runs.
pub struct Graphics {
    socket: PathBuf,
    folder: PathBuf,
    display: (u32, u32),
}

impl Graphics {
    pub fn new(places: &Places, display: (u32, u32)) -> Self {
        Self {
            socket: places.socket("graphics"),
            folder: places.data().join("graphics"),
            display,
        }
    }

    /// The variable by which Vulkan's loader chooses among the drivers, and
    /// the name of the one that draws on the processor.
    const fn processor() -> (&'static str, &'static str) {
        ("VK_LOADER_DRIVERS_SELECT", "lvp_icd*")
    }

    /// Whether this PC has a card with a 3D engine.
    fn has_card() -> bool {
        let nodes = fs::read_dir("/dev/dri").into_iter().flatten().flatten();
        nodes
            .map(|node| node.file_name())
            .any(|name| name.to_string_lossy().starts_with("renderD"))
    }

    /// Lets the host reach the card, if there is one, from the system's
    /// sandbox.
    pub fn allow(sandbox: &mut Command) {
        let see = |sandbox: &mut Command, how: &str, path: &str| {
            sandbox.args([how, path, path]);
        };
        see(sandbox, "--ro-bind-try", "/run/opengl-driver");
        if !Self::has_card() {
            let (variable, driver) = Self::processor();
            sandbox.args(["--setenv", variable, driver]);
            return;
        }
        for folder in ["/sys/bus", "/sys/class", "/sys/dev", "/sys/devices"] {
            see(sandbox, "--ro-bind-try", folder);
        }
        see(sandbox, "--dev-bind-try", "/dev/dri");
        for device in fs::read_dir("/dev").into_iter().flatten().flatten() {
            if let Some(name) = device.file_name().to_str()
                && name.starts_with("nvidia")
            {
                see(sandbox, "--dev-bind", &format!("/dev/{name}"));
            }
        }
    }

    /// Starts the host, on the processor when the card's driver lacks
    /// something that Metal needs.
    pub fn start(&self) -> Result<Child, String> {
        fs::create_dir_all(&self.folder).map_err(|error| error.to_string())?;
        self.attempt(None)
            .or_else(|_| self.attempt(Some(Self::processor())))
    }

    /// One start, which is done once the host listens.
    fn attempt(&self, drivers: Option<(&str, &str)>) -> Result<Child, String> {
        // The last one's.
        let _ = fs::remove_file(&self.socket);
        let (width, height) = self.display;
        let mut host = Command::new("gpu-host")
            .args(["--mode", &format!("{width}x{height}")])
            .arg(&self.socket)
            .env("HOME", &self.folder)
            .env("XDG_CACHE_HOME", self.folder.join(".cache"))
            .envs(drivers)
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("gpu-host would not run: {error}"))?;
        let (tell, told) = mpsc::channel();
        if let Some(said) = host.stderr.take() {
            thread::spawn(move || {
                for line in BufReader::new(said).lines().map_while(Result::ok) {
                    eprintln!("{line}");
                    if line.starts_with("gpu-host: listening on") {
                        // Nobody waits for it when it was too late.
                        let _ = tell.send(());
                    }
                }
            });
        }
        if told.recv_timeout(Duration::from_mins(1)).is_ok() {
            return Ok(host);
        }
        // It may have ended by itself.
        let _ = host.kill();
        let _ = host.wait();
        Err(t!("The graphics host did not start").to_owned())
    }

    /// What the kernel of `system` is told of it. Core Animation leaves out
    /// what Vulkan has no equal for (iDroid's Gpu.java).
    pub fn tell(&self, system: System, kernel: &mut Command) {
        kernel.arg("--gpu").arg(&self.socket);
        kernel.args(["--gpu-not", "cameracaptured"]);
        if !system.is_mac() {
            for setting in [
                "CA_DISABLE_PRECOMPILED_PIPELINES=1",
                "CA_DISABLE_COMPRESSED_CG_IMAGES=1",
            ] {
                kernel.args(["--system-env", setting]);
            }
        }
        for setting in [
            "RB_DISABLE_GPU=1",
            "CA_DISABLE_COMPUTE_BLUR=1",
            "CA_DISABLE_BACKDROP_COMPUTE=1",
            "CA_DISABLE_COMPUTE_COPY_BASE_MIP=1",
            "CA_DISABLE_COMPUTE_DOWNSAMPLE_BLUR=1",
        ] {
            kernel.args(["--system-env", setting]);
        }
    }
}
