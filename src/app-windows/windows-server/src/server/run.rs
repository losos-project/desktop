//! Starting the server, and the command line.

use std::net::TcpListener;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use app_server_core::{serve, Hub, Options};
use windows_console::Quiet;

use super::Windows;
use crate::apps::Apps;
use crate::tracker::Tracker;

impl Windows {
    /// Starts the server on `listener`: the window thread, the connections.
    ///
    /// # Panics
    ///
    /// When the system cannot start a thread.
    pub fn start(token: String, listener: TcpListener) -> Arc<Hub> {
        let hub = Arc::new(Hub::new(token));
        let apps = Arc::new(Apps::new());
        let (tracking, known) = (hub.clone(), apps.clone());
        thread::Builder::new()
            .name("windows".into())
            .spawn(move || Tracker::run(&tracking, known))
            .expect("spawning the window thread");
        serve(
            &Arc::new(Windows {
                hub: hub.clone(),
                apps,
            }),
            &hub,
            listener,
        );
        hub
    }

    /// The command line: `apps`, `selftest`, `quiet` with a console
    /// program to run without its window, or the server itself.
    pub fn main() -> ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().is_some_and(|word| word == "quiet") {
            // Attaching would keep the window of the batch file open.
            return Quiet::new(&args[1..]).map_or(ExitCode::from(2), Quiet::run);
        }
        windows_console::attach_parent();
        match args.first().map(String::as_str) {
            Some("apps") => {
                let apps = Apps::new().installed();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&apps).unwrap_or_default()
                );
                return ExitCode::SUCCESS;
            }
            Some("selftest") => return crate::selftest::SelfTest::run(&args[1..]),
            _ => {}
        }
        match Self::serve_forever(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err((code, message)) => {
                eprintln!("windows-app-server: {message}");
                ExitCode::from(code)
            }
        }
    }

    fn serve_forever(args: &[String]) -> Result<(), (u8, String)> {
        let data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
        let default_token = Path::new(&data).join("LosOS App Server").join("token");
        let options = Options::parse(args, default_token).map_err(|e| (2, e))?;
        let token = options.token().map_err(|e| (2, e))?;
        let listener = TcpListener::bind(options.listen)
            .map_err(|e| (1, format!("listening on {}: {e}", options.listen)))?;
        eprintln!("listening on {}", options.listen);
        Self::start(token, listener);
        // The threads do the work; this one only has to stay.
        loop {
            thread::park();
        }
    }
}
