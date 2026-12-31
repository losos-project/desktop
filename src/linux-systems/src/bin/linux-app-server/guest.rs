//! A Linux system, as the PC's app windows know it.

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

use app_server_core::files::Opener;
use app_windows_machine::{Guest, Waypipe};
use app_windows_protocol::AppInfo;

use crate::{apps::Apps, os::Os, sound::Sound};

/// The system this runs in.
pub struct Linux;

impl Linux {
    /// How the system's Mesa and GTK are to draw: with the PC's card, whose
    /// virtual one takes Vulkan, or with the processor.
    const fn drawing(card: bool) -> &'static [(&'static str, &'static str)] {
        if card {
            &[("MESA_LOADER_DRIVER_OVERRIDE", "zink")]
        } else {
            &[("GSK_RENDERER", "cairo")]
        }
    }
}

impl Guest for Linux {
    fn name() -> String {
        Os::name()
    }

    fn apps() -> Vec<AppInfo> {
        Apps::installed().listed()
    }

    fn app(id: &str, file: Option<&str>, waypipe: &Waypipe) -> Result<Command, String> {
        let apps = Apps::installed();
        let app = apps
            .find(id)
            .ok_or_else(|| format!("{} has no app {id}", Os::name()))?;
        let stay = env::current_exe().map_err(|why| why.to_string())?;
        let mut sound = OsString::from("unix:");
        sound.push(Sound::socket());
        // Apps for X11 come through Xwayland, each with one of its own.
        let mut command = waypipe.run("waypipe", &["--xwls"]);
        command
            .arg(stay)
            .arg("stay")
            .args(app.words(file))
            .env("PULSE_SERVER", sound)
            .env("XDG_SESSION_TYPE", "wayland")
            .envs(
                Self::drawing(Path::new("/dev/dri/renderD128").exists())
                    .iter()
                    .copied(),
            )
            .current_dir(app.folder().unwrap_or_else(Os::home));
        Ok(command)
    }

    fn packages() -> Option<(PathBuf, Opener)> {
        // Where the systems' installers may read as the user they drop to.
        Some((PathBuf::from("/var/tmp/losos-packages"), Os::install))
    }
}
