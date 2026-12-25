//! Starting the server, and the command line.

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use app_server_core::{serve, Hub, Options};

use super::Mac;
use crate::{apps, capture, input};

pub fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("permissions") => {
            let missing = input::request_permissions();
            if missing.is_empty() {
                println!("Screen Recording and Accessibility are allowed");
                return ExitCode::SUCCESS;
            }
            println!(
                "still to allow in System Settings › Privacy & Security: {}",
                missing.join(", ")
            );
            return ExitCode::FAILURE;
        }
        Some("apps") => {
            println!(
                "{}",
                serde_json::to_string_pretty(&apps::installed()).unwrap()
            );
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let options = match Options::parse(
        &args,
        Path::new(&home).join("Library/Application Support/LosOS App Server/token"),
    ) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("macos-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let token = match options.token() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("macos-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let listener = match std::net::TcpListener::bind(options.listen) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("macos-app-server: listening on {}: {e}", options.listen);
            return ExitCode::FAILURE;
        }
    };
    // Asked now, while nobody is connected, so that macOS's own prompts
    // show the first time the server runs rather than mid-session.
    let missing = input::request_permissions();
    if !missing.is_empty() {
        eprintln!(
            "waiting for {} to be allowed in System Settings",
            missing.join(" and ")
        );
    }
    eprintln!("listening on {}", options.listen);

    let hub = Arc::new(Hub::new(token));
    let tracker = hub.clone();
    thread::Builder::new()
        .name("windows".into())
        .spawn(move || capture::track(&tracker))
        .expect("spawning the window thread");
    serve(&Arc::new(Mac), &hub, listener);

    // AppKit and ScreenCaptureKit hand some work to the main queue, which
    // only runs while the main thread runs its run loop.
    apps::run_main_loop();
    ExitCode::SUCCESS
}
