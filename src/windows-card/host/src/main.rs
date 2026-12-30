//! Runs the Vulkan commands of Windows' apps on the PC's graphics card
//! (docs/windows-graphics.md): `losos-windows-card SOCKET [COMMAND...]`.
//!
//! SOCKET is QEMU's end of windows-card-server's serial port. COMMAND says
//! with its exit code whether Windows' apps may use the card.

mod confine;
mod files;
mod memory;
mod permission;
mod programs;
mod session;

use std::ffi::OsString;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

use losos_app_machine::Card;
use miette::{Context, IntoDiagnostic, Result, miette};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;
use windows_card_renderer::Renderer;
use windows_card_shared_memory::Maker;

use confine::Confine;
use memory::Memory;
use permission::Permission;
use programs::Programs;
use session::Session;

fn main() -> Result<ExitCode> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();
    let mut arguments = std::env::args_os().skip(1);
    let socket = arguments.next().ok_or_else(|| miette!("which socket?"))?;
    Program {
        permission: Permission::new(arguments.collect()),
        socket,
    }
    .run()
}

/// How this program says that there is nothing to do, so that systemd does
/// not start it again (nixos/modules/windows-card.nix).
enum End {
    /// No card of this PC can draw for Windows.
    NoCard = 3,
}

/// What this program was started with.
struct Program {
    socket: OsString,
    permission: Permission,
}

impl Program {
    /// Serves one start of Windows. virglrenderer starts once in a process,
    /// so systemd starts this program again for the next.
    fn run(self) -> Result<ExitCode> {
        // A driver that the person chose is taken as it is.
        let Some(driver) = std::env::var_os("VK_DRIVER_FILES") else {
            let Some(card) = Card::find() else {
                info!("no graphics card here can draw for Windows' apps");
                return Ok(ExitCode::from(End::NoCard as u8));
            };
            info!(node = %card.node().display(), "Windows' apps draw with the card");
            return Self::again(&card.drivers);
        };
        let maker = Maker::open()
            .into_diagnostic()
            .wrap_err("opening /dev/udmabuf")?;
        let port = Self::connect(Path::new(&self.socket));
        let memory = Memory::behind(&port)
            .into_diagnostic()
            .wrap_err("looking for Windows' memory")?;
        Confine::new(Some(driver)).enforce()?;
        let renderer = Renderer::start().into_diagnostic()?;
        let programs = Programs::new(renderer, maker, memory, self.permission);
        info!("Windows is connected");
        if let Err(error) = Session::new(port, programs).serve() {
            warn!(%error, "Windows is gone");
        }
        Ok(ExitCode::SUCCESS)
    }

    /// Starts this program anew with the driver of the card that was found,
    /// which virglrenderer's processes read from the environment.
    fn again(drivers: &OsString) -> Result<ExitCode> {
        let error = Command::new("/proc/self/exe")
            .args(std::env::args_os().skip(1))
            .env("VK_DRIVER_FILES", drivers)
            .exec();
        Err(error).into_diagnostic()
    }

    /// Waits for QEMU, which makes the socket when it starts.
    fn connect(socket: &Path) -> UnixStream {
        loop {
            match UnixStream::connect(socket) {
                Ok(port) => return port,
                Err(_) => std::thread::sleep(Duration::from_secs(1)),
            }
        }
    }
}
