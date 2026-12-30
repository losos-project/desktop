//! One connection from the PC.

use std::{
    io,
    net::Shutdown,
    os::unix::process::CommandExt as _,
    process::{Child, Command, Stdio},
    thread,
};

use app_windows_protocol::{self as protocol, ErrorMessage, Launch, Message};
use vsock::{VMADDR_CID_HOST, VsockAddr, VsockStream};

use crate::apps::Apps;

/// A connection.
pub struct Session {
    stream: VsockStream,
    peer: VsockAddr,
}

impl Session {
    /// waypipe, beside this program.
    const WAYPIPE: &str = "/usr/local/libexec/losos/waypipe";

    pub fn new(stream: VsockStream, peer: VsockAddr) -> Self {
        Self { stream, peer }
    }

    /// Answers until the PC hangs up, or until the app it had started is over.
    pub fn serve(mut self) {
        // Programs in here have no business with it.
        if self.peer.cid() != VMADDR_CID_HOST {
            return;
        }
        while let Ok(message) = protocol::read(&mut self.stream) {
            let answer = match message {
                Message::ListApps => Message::Apps(Apps::installed().listed()),
                Message::Launch(launch) => match self.run(&launch) {
                    Ok(()) => return,
                    Err(message) => Message::Error(ErrorMessage { message }),
                },
                other => {
                    eprintln!("darwin-app-server: ignoring {other:?}");
                    continue;
                }
            };
            if protocol::write(&mut self.stream, &answer).is_err() {
                return;
            }
        }
    }

    /// Runs an app until it ends, or the PC hangs up, which ends it: with its
    /// windows gone, nobody could. A Mac app would otherwise stay for good.
    fn run(&mut self, launch: &Launch) -> Result<(), String> {
        let mut waypipe = Self::start(launch)?;
        let group = waypipe.id();
        let line = self.stream.try_clone().map_err(|why| why.to_string())?;
        let ended = thread::spawn(move || {
            // How it ends is the app's business.
            let _ = waypipe.wait();
            let _ = line.shutdown(Shutdown::Both);
        });
        // The PC says nothing more, so this is over when the line is.
        let _ = io::copy(&mut self.stream, &mut io::sink());
        if !ended.is_finished() {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", "--", &format!("-{group}")])
                .status();
        }
        let _ = ended.join();
        Ok(())
    }

    /// The app under waypipe, both in a process group of their own.
    fn start(launch: &Launch) -> Result<Child, String> {
        let (id, apps) = (&launch.id, Apps::installed());
        let app = apps
            .find(id)
            .ok_or_else(|| format!("PureDarwin has no app {id}"))?;
        let folder = Apps::runtime_folder().map_err(|why| why.to_string())?;
        let port = launch.windows.ok_or("no port to show windows at")?;
        Command::new(Self::WAYPIPE)
            .args(["--no-gpu", "--compress", "none", "--vsock", "--socket"])
            .args([&port.to_string(), "server", "--"])
            .arg(app.program())
            .env("XDG_RUNTIME_DIR", folder)
            // What Vulkan drew on the card comes through waypipe as shared
            // memory, so Mesa is not to look for buffers of the card's own.
            .env("MESA_VK_WSI_DEBUG", "sw")
            .stdin(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|why| format!("starting {}: {why}", app.name()))
    }
}
