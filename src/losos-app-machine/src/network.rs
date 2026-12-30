//! The network of an app that runs without a machine.

use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::thread::sleep;
use std::time::Duration;

use miette::{Context, IntoDiagnostic, Result, bail};

use crate::instance::Instance;
use crate::tool::{Tool, Tools};
use crate::walls::Resolver;

/// `pasta` beside the app: it carries what the app's own network namespace
/// sends, and nothing in that leads to this computer.
#[derive(Debug)]
pub struct Network;

impl Network {
    /// Where the app's side says that its namespaces are there.
    pub fn listen(instance: &Instance) -> Result<Door> {
        let listener = UnixListener::bind(instance.door()).into_diagnostic()?;
        listener.set_nonblocking(true).into_diagnostic()?;
        Ok(Door(listener))
    }

    /// The folder that Flatpak is to give the app for the names of servers,
    /// as `flatpak-session-helper` makes it. This computer's own resolver
    /// is out of the app's reach, and `pasta` has another address for it.
    pub fn name(instance: &Path) -> Result<PathBuf> {
        let folder = instance.join("names");
        std::fs::create_dir_all(&folder).into_diagnostic()?;
        for file in ["hosts", "host.conf", "gai.conf"] {
            // Most computers have not all of them.
            let _ = std::fs::copy(Path::new("/etc").join(file), folder.join(file));
        }
        let resolver = format!("nameserver {}\n", Resolver::address());
        std::fs::write(folder.join("resolv.conf"), resolver).into_diagnostic()?;
        Ok(folder)
    }

    /// Gives the namespace of `process` its network. It is there once this
    /// returns; `pasta` goes on, and ends with that process.
    pub fn attach(tools: &Tools, instance: &Instance, process: u32) -> Result<()> {
        let status = tools
            .command(Tool::Pasta)
            .args(["--config-net", "--quiet", "--no-map-gw", "--pid"])
            .arg(instance.pasta())
            // By itself it hands the app every port that is open here, and
            // the other way round.
            .args(["-t", "none", "-u", "none", "-T", "none", "-U", "none"])
            .args(Resolver::options())
            .arg(process.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .into_diagnostic()
            .wrap_err("starting pasta")?;
        if !status.success() {
            bail!("the app has no network: pasta: {status}");
        }
        Ok(())
    }
}

/// The app waits behind it for its network.
#[derive(Debug)]
pub struct Door(UnixListener);

impl Door {
    /// The app's side, once it is there. It goes on at the first byte, and
    /// ends when this is dropped.
    pub fn accept(&self, program: &mut Child) -> Result<UnixStream> {
        loop {
            if let Ok((inside, _)) = self.0.accept() {
                return Ok(inside);
            }
            if let Some(status) = program.try_wait().into_diagnostic()? {
                bail!("the app did not start: {status}");
            }
            sleep(Duration::from_millis(1));
        }
    }
}
