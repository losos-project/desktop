//! windows-app-server: the app server that runs inside Windows
//! (docs/app-windows.md). It lists the guest's apps, streams their windows
//! as H.264 and takes the host's input, in the protocol every guest speaks.
//!
//! It is a Windows-subsystem program, so the task that starts it at sign-in
//! opens no console. It is built from crates with safe interfaces to Windows,
//! so it has no unsafe code of its own. It runs on Windows only.

#![cfg_attr(windows, windows_subsystem = "windows")]

// Which windows the host should not see. Plain tables, tested on any system.
#[cfg_attr(not(windows), allow(dead_code))]
mod filter;

#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod encode;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod keymap;
#[cfg(windows)]
mod menus;
#[cfg(windows)]
mod pixels;
#[cfg(windows)]
mod selftest;
#[cfg(windows)]
mod server;
#[cfg(windows)]
mod tracker;
#[cfg(windows)]
mod uia;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    server::Windows::main()
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("windows-app-server runs on Windows only");
    std::process::ExitCode::FAILURE
}
