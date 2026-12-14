//! Starting the server, and the command line.

use std::net::TcpListener;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use app_server_core::{serve, Hub, Options};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

use crate::{apps, encode, tracker};

use super::Windows;

/// What the process needs before it touches a window: COM, Media
/// Foundation, and real pixels instead of Windows' stretched ones.
pub fn prepare() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    if let Err(e) = encode::startup() {
        eprintln!("starting Media Foundation: {e}");
    }
}

/// Starts the server on `listener`: the window thread, the connections.
pub fn start(token: String, listener: TcpListener) -> Arc<Hub> {
    let hub = Arc::new(Hub::new(token));
    let tracking = hub.clone();
    thread::Builder::new()
        .name("windows".into())
        .spawn(move || tracker::track(&tracking))
        .expect("spawning the window thread");
    serve(&Arc::new(Windows { hub: hub.clone() }), &hub, listener);
    hub
}

pub fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    prepare();
    match args.first().map(String::as_str) {
        Some("apps") => {
            println!(
                "{}",
                serde_json::to_string_pretty(&apps::installed()).unwrap()
            );
            return ExitCode::SUCCESS;
        }
        Some("selftest") => return crate::selftest::run(&args[1..]),
        _ => {}
    }
    let data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    let options = match Options::parse(
        &args,
        Path::new(&data).join("LosOS App Server").join("token"),
    ) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("windows-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let token = match options.token() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("windows-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let listener = match TcpListener::bind(options.listen) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("windows-app-server: listening on {}: {e}", options.listen);
            return ExitCode::FAILURE;
        }
    };
    eprintln!("listening on {}", options.listen);
    start(token, listener);
    // The threads do the work; this one only has to stay.
    loop {
        thread::park();
    }
}
