//! Running a system: `ikernel` answers what its programs ask of Apple's
//! kernel, in QEMU's emulation of their processor.

use std::{
    ffi::OsString, os::unix::process::CommandExt as _, process::Command, thread, time::Duration,
};

use crate::{
    graphics::Graphics, guest_files::GuestFiles, installer::Installer, mac_files::MacFiles,
    network::Network, places::Places, system::System,
};

/// A system to run.
pub struct Kernel(System);

impl Kernel {
    pub const fn of(system: System) -> Self {
        Self(system)
    }

    /// iDroid's kernel program in QEMU (apple-systems/default.nix).
    const fn name() -> &'static str {
        "apple-systems-kernel"
    }

    /// Readies the system, and becomes the network that `boot` runs in.
    pub fn run(&self) -> Result<(), String> {
        let places = Places::of(self.0);
        places.make().map_err(|error| error.to_string())?;
        // A system that crashed leaves a screen that looks ready.
        let _ = std::fs::remove_file(places.screen());
        GuestFiles::new(self.0, &places).place()?;
        let this = std::env::current_exe().map_err(|error| error.to_string())?;
        let error = Network::around(&this).args([self.0.key(), "kernel"]).exec();
        Err(format!("pasta would not run: {error}"))
    }

    /// Runs the system until it ends.
    pub fn boot(&self) -> Result<(), String> {
        let places = Places::of(self.0);
        let _described = Network::describe(places.data())?;
        // macOS's is its folder, and ready once it is unpacked.
        if !self.0.is_mac() && !places.data().join("disks/disk0s1").exists() {
            self.format(&places)?;
        }
        if self.0.is_ios() {
            let installer = Installer::of(&places);
            thread::spawn(move || {
                while installer.locate().is_err() {
                    thread::sleep(Duration::from_secs(5));
                }
            });
        }
        let mut sandbox = Self::apart(&places);
        if self.0.metal_display().is_some() {
            Graphics::allow(&self.0.app(), &mut sandbox);
            Self::keep_folders(&mut sandbox);
            let this = std::env::current_exe().map_err(|error| error.to_string())?;
            sandbox.arg("--").arg(this).args([self.0.key(), "draw"]);
        } else {
            sandbox
                .args(["--", Self::name()])
                .args(self.options(&places));
        }
        self.wait_for(&mut sandbox)
    }

    /// Runs the system beside its graphics host, in the sandbox of both:
    /// each has to see the other's process.
    pub fn draw(&self) -> Result<(), String> {
        let places = Places::of(self.0);
        let display = self.0.metal_display().ok_or("it draws without one")?;
        let graphics = Graphics::new(&places, display);
        let _host = graphics.start()?;
        let mut kernel = Command::new(Self::name());
        graphics.tell(self.0, &mut kernel);
        self.wait_for(kernel.args(self.options(&places)))
    }

    fn wait_for(&self, program: &mut Command) -> Result<(), String> {
        match program.status() {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!("{} ended: {status}", self.0.name())),
            Err(error) => Err(format!("{} would not run: {error}", self.0.name())),
        }
    }

    /// The first start's: the system formats its disk itself.
    fn format(&self, places: &Places) -> Result<(), String> {
        let ended = Self::apart(places)
            .args(["--", "fwprep", "data", "-ikernel"])
            .arg(Self::program()?)
            .arg("-root")
            .arg(places.root())
            .status()
            .map_err(|error| format!("bwrap would not run: {error}"))?;
        ended
            .success()
            .then_some(())
            .ok_or_else(|| format!("{} could not format its disk", self.0.name()))
    }

    /// What `ikernel` is told, the system's first program last.
    fn options(&self, places: &Places) -> Vec<OsString> {
        let mut options: Vec<OsString> = vec![
            "--root".into(),
            places.root().into(),
            "--panel-port".into(),
            "0".into(),
            "--panel-socket".into(),
            places.screen().into(),
            "--audio-socket".into(),
            places.socket("sound").into(),
            "--battery-socket".into(),
            places.socket("battery").into(),
        ];
        let mut add = |more: &[&str]| options.extend(more.iter().map(OsString::from));
        if self.0 == System::Ios {
            // The same layout as the iPhone's own three times finer picture,
            // for less than half the work.
            add(&["--phone-display", "780x1688@2"]);
        }
        if self.0.is_ios() {
            // Drawn without a graphics card, going Home can otherwise end
            // the system's screen (iDroid's Kernel.java).
            add(&["--system-env", "CA_DISABLE_ASYNCHRONOUS=1"]);
        }
        if let Some(panel) = MacFiles::panel(self.0) {
            add(&["--panel", &panel, "--touch-rotate", "0"]);
        }
        add(&["--refresh", "60", "/sbin/launchd"]);
        options
    }

    /// `ikernel` runs the system's programs in processes of this person's,
    /// so it gets only the system's own files.
    fn apart(places: &Places) -> Command {
        let mut bwrap = Command::new("bwrap");
        bwrap
            .args(["--unshare-pid", "--unshare-ipc", "--unshare-uts"])
            .args(["--cap-drop", "ALL", "--die-with-parent", "--new-session"])
            .args(["--clearenv", "--setenv", "PATH"])
            .arg(std::env::var_os("PATH").unwrap_or_default())
            .args(["--ro-bind", "/nix/store", "/nix/store"])
            .args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"])
            .args(["--ro-bind", "/sys/devices/system/cpu"])
            .arg("/sys/devices/system/cpu");
        let runtime = places.socket("");
        for folder in [places.data(), runtime.as_path()] {
            bwrap.arg("--bind").arg(folder).arg(folder);
        }
        bwrap.arg("--chdir").arg(places.data());
        bwrap
    }

    /// Tells this program in a sandbox where the person's folders are.
    fn keep_folders(sandbox: &mut Command) {
        for name in ["HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR"] {
            if let Some(folder) = std::env::var_os(name) {
                sandbox.args(["--setenv", name]).arg(folder);
            }
        }
    }

    /// Where the kernel program is, for `fwprep`, which does not look.
    fn program() -> Result<std::path::PathBuf, String> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .map(|folder| folder.join(Self::name()))
            .find(|program| program.is_file())
            .ok_or_else(|| format!("{} is not installed", Self::name()))
    }
}
