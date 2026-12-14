//! `windows-app-server selftest [OUTDIR]`: the server and a client of its own
//! on this machine, which lists the apps, starts Notepad, watches its window
//! for a few seconds, types into it and keeps every window's H.264 as
//! `window-ID.h264` for someone to decode and look at. CI runs it on
//! GitHub's Windows runners (.github/workflows/app-windows.yml).
//!
//! It stands in for the host: a Windows runner has no `LosOS` desktop to
//! connect from.

mod client;
mod readback;
mod watching;

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use app_windows_protocol::Message;

use client::Client;
use watching::Watching;

/// The self-test.
pub struct SelfTest;

impl SelfTest {
    /// Runs the test, saving what it sees in the folder named first.
    pub fn run(args: &[String]) -> ExitCode {
        let out: PathBuf = args.first().map_or("selftest-out".into(), PathBuf::from);
        if let Err(e) = std::fs::create_dir_all(&out) {
            eprintln!("{}: {e}", out.display());
            return ExitCode::FAILURE;
        }
        match Self::test(&out) {
            Ok(()) => {
                println!("selftest passed");
                ExitCode::SUCCESS
            }
            Err(e) => {
                println!("selftest failed: {e}");
                ExitCode::FAILURE
            }
        }
    }

    fn test(out: &Path) -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let address = listener.local_addr().map_err(|e| e.to_string())?;
        crate::server::Windows::start("selftest".into(), listener);

        let mut client = Client::connect(address)?;
        client.welcome()?;
        client.apps(out)?;

        // An app with a window of its own and a text box to type into.
        let mut notepad = Command::new("notepad.exe")
            .spawn()
            .map_err(|e| format!("starting notepad.exe: {e}"))?;
        client.send(&Message::Watch)?;
        let result = Watching::new(out).run(&mut client);
        let _ = notepad.kill();
        result
    }
}
