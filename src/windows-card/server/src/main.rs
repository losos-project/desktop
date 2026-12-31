//! In Windows, the way from programs to the PC's graphics card
//! (docs/windows-graphics.md). It runs as SYSTEM, which may keep memory in
//! place. `windows-card-server open APP` starts an app of the Start menu so
//! that it draws with the card, and `open PROGRAM FILE` a program with a file.

// It opens no console.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod open;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    match (arguments.next().as_deref(), arguments.next()) {
        (None, _) => windows::Windows::serve(),
        (Some("open"), Some(app)) => open::Open::new(app, arguments.next())?.ask(),
        (Some("start"), Some(app)) => open::Open::new(app, arguments.next())?.start(),
        // `start` asks this of a process of its own.
        (Some("draws"), None) => windows_card_system::Libraries::new()?
            .draw()
            .then_some(())
            .ok_or_else(|| std::io::ErrorKind::Unsupported.into()),
        _ => Err(std::io::ErrorKind::InvalidInput.into()),
    }
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("windows-card-server runs on Windows only");
    std::process::ExitCode::FAILURE
}
