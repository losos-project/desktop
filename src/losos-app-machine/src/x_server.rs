//! The X server of an app that runs directly.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitCode, Stdio};
use std::thread::sleep;
use std::time::Duration;

use miette::{IntoDiagnostic, Result, bail};

use crate::inside::Inside;
use crate::port::Port;
use crate::tool::{Tool, Tools};

/// One for the app alone. It is waypipe's, whose windows the desktop knows as
/// this app's. It listens at a path, which the app has, and at a name in its
/// network. Flatpak refuses an app such names, and libxcb then gives up, so
/// the server has a network of its own and the app finds no such name.
#[derive(Debug)]
pub struct XServer<'a> {
    tools: &'a Tools,
    folder: &'a Path,
}

impl<'a> XServer<'a> {
    /// Where an app looks for its X server, and the server listens.
    pub(crate) const fn sockets() -> &'static str {
        "/tmp/.X11-unix"
    }

    pub(crate) fn new(tools: &'a Tools, folder: &'a Path) -> Self {
        Self { tools, folder }
    }

    /// What the app sees there instead of the desktop's X server, whose
    /// programs read each other's keys.
    pub(crate) fn own_sockets(folder: &Path) -> Result<PathBuf> {
        let own = folder.join("x11");
        std::fs::create_dir_all(&own).into_diagnostic()?;
        Ok(own)
    }

    /// Starts it, and says which display it is.
    pub(crate) fn start(&self) -> Result<(Child, String)> {
        let display = self.folder.join("display");
        // What waypipe starts outlives it, but not its process namespace.
        let mut server = self.tools.command(Tool::Setpriv);
        server
            .args(["--pdeathsig", "KILL"])
            .arg(self.tools.path(Tool::Unshare))
            .args(["--net", "--mount", "--pid", "--fork", "--kill-child", "--"])
            .arg(std::env::current_exe().into_diagnostic()?)
            .args(["x-server".as_ref(), self.folder.as_os_str()])
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        let mut server = server.spawn().into_diagnostic()?;
        loop {
            if let Ok(display) = std::fs::read_to_string(&display) {
                return Ok((server, display));
            }
            if let Some(status) = server.try_wait().into_diagnostic()? {
                bail!("the app's X server ended: {status}");
            }
            sleep(Duration::from_millis(1));
        }
    }

    /// `x-server <folder>`: the first program in the server's namespaces.
    ///
    /// # Errors
    /// When its folders cannot be mounted, or waypipe does not start.
    pub fn main(arguments: &[String]) -> Result<ExitCode> {
        let [folder] = arguments else {
            bail!("usage: losos-app-machine x-server <folder>");
        };
        let tools = Tools::from_environment()?;
        Err(XServer::new(&tools, Path::new(folder)).become_it()?).into_diagnostic()
    }

    fn become_it(&self) -> Result<std::io::Error> {
        // It leaves a lock in `/tmp`, which nobody would take away.
        let sockets = Path::new(Self::sockets());
        Inside::empty(Path::new("/tmp"), c"mode=0700")?;
        std::fs::create_dir(sockets).into_diagnostic()?;
        Inside::show(&Self::own_sockets(self.folder)?, sockets)?;
        let mut server = self.tools.without_rights("KILL");
        server
            .arg(self.tools.path(Tool::Waypipe))
            .args(["--no-gpu", "--xwls", "--socket"])
            .arg(self.folder.join("sockets").join(Port::Windows.socket()))
            .args(["server", "--"])
            .arg(std::env::current_exe().into_diagnostic()?)
            .arg("display")
            .arg(self.folder.join("display"))
            // xwayland-satellite is beside it.
            .env("PATH", self.tools.folder());
        Ok(server.exec())
    }

    /// `display <file>`, which waypipe starts beside the X server: says which
    /// it is, and stays, for waypipe ends with it.
    ///
    /// # Errors
    /// When there is no X server, or the file cannot be written.
    pub fn display(arguments: &[String]) -> Result<ExitCode> {
        let [file] = arguments else {
            bail!("usage: losos-app-machine display <file>");
        };
        let display = std::env::var("DISPLAY").into_diagnostic()?;
        // Whole, for whoever finds it.
        let written = format!("{file}.new");
        std::fs::write(&written, display).into_diagnostic()?;
        std::fs::rename(written, file).into_diagnostic()?;
        loop {
            std::thread::park();
        }
    }
}
