//! Windows' app server: what runs inside Windows so that LosOS shows each of
//! its windows as a window of its own (docs/app-windows.md).
//!
//!     windows-app-server [--listen ADDR:PORT] [--token-file PATH]
//!     windows-app-server apps             print the apps it would list, as JSON
//!     windows-app-server selftest [DIR]   run against itself, keeping each window's video
//!
//! It lists the apps of Windows' Start menu, starts them, and sends every
//! window on its own: captured alone with Windows.Graphics.Capture, whatever
//! covers it on Windows' own screen, and encoded to H.264 by Media
//! Foundation. Input comes back as Linux key codes and pointer positions in
//! the window, and goes in through SendInput; windows are raised, resized and
//! closed, and the menu bars of programs that have one read and picked. A
//! file the host sends, such as an installer downloaded there, lands in
//! Downloads and opens.

#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod capture;
// Plain arithmetic, tested on any system.
#[cfg_attr(not(windows), allow(dead_code))]
mod convert;
#[cfg(windows)]
mod encode;
#[cfg(windows)]
mod input;
// Plain tables, tested on any system.
#[cfg_attr(not(windows), allow(dead_code))]
mod keymap;
#[cfg(windows)]
mod menus;
#[cfg(windows)]
mod selftest;
#[cfg(windows)]
mod server;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    server::main()
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("windows-app-server runs on Windows only");
    std::process::ExitCode::FAILURE
}
