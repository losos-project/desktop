//! Running a system: `ikernel` answers what its programs ask of Apple's
//! kernel, in QEMU's emulation of their processor.

use std::{os::unix::process::CommandExt as _, process::Command, thread, time::Duration};

use crate::{
    guest_files::GuestFiles, installer::Installer, network::Network, places::Places, system::System,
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
        if !places.data().join("disks/disk0s1").exists() {
            self.format(&places)?;
        }
        if self.0.has_helpers() {
            let installer = Installer::of(&places);
            thread::spawn(move || {
                while installer.locate().is_err() {
                    thread::sleep(Duration::from_secs(5));
                }
            });
        }
        let ended = self.command(&places).status();
        match ended {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!("{} ended: {status}", self.0.name())),
            Err(error) => Err(format!("bwrap would not run: {error}")),
        }
    }

    /// The first start's: the system formats its disk itself.
    fn format(&self, places: &Places) -> Result<(), String> {
        let ended = Self::apart(places)
            .args(["fwprep", "data", "-ikernel"])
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

    fn command(&self, places: &Places) -> Command {
        let mut command = Self::apart(places);
        command
            .args([Self::name(), "--root"])
            .arg(places.root())
            .args(["--panel-port", "0", "--panel-socket"])
            .arg(places.screen())
            .arg("--audio-socket")
            .arg(places.socket("sound"))
            .arg("--battery-socket")
            .arg(places.socket("battery"));
        if self.0 == System::Ios {
            // The same layout as the iPhone's own three times finer picture,
            // for less than half the work.
            command.args(["--phone-display", "780x1688@2"]);
        }
        if self.0.has_helpers() {
            // Drawn without a graphics card, going Home can otherwise end
            // the system's screen (iDroid's Kernel.java).
            command.args(["--system-env", "CA_DISABLE_ASYNCHRONOUS=1"]);
        }
        command.args(["--refresh", "60", "/sbin/launchd"]);
        command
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
        bwrap.arg("--chdir").arg(places.data()).arg("--");
        bwrap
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
