//! The guest's apps: listed as entries here, printed, and started.

use std::path::PathBuf;
use std::time::Duration;

use app_windows_protocol::{self as protocol, AppInfo, Launch, Message};

use crate::options::Options;
use crate::{entries, link, show};

/// Writes the guest's apps as entries here.
pub fn sync(options: &Options, apps: &[AppInfo]) {
    let places = match entries::Places::of_this_user() {
        Ok(p) => p,
        Err(e) => return eprintln!("app-windows: {e}"),
    };
    match entries::sync(&places, &options.prefix, &options.name, &options.exec, apps) {
        Ok(n) => eprintln!("app-windows: {n} {} apps listed", options.name),
        Err(e) => eprintln!("app-windows: listing {} apps: {e}", options.name),
    }
}

pub fn apps(options: &Options) -> Result<(), String> {
    let (welcome, link, mut reader) = link::connect(&options.target)?;
    eprintln!("{} runs {}", welcome.name, welcome.system);
    link.send(Message::ListApps);
    loop {
        match protocol::read(&mut reader).map_err(|e| e.to_string())? {
            Message::Apps(apps) => {
                sync(options, &apps);
                for app in &apps {
                    println!("{}\t{}", app.id, app.name);
                }
                return Ok(());
            }
            Message::Error(e) => return Err(e.message),
            _ => {}
        }
    }
}

/// Where `show` notes that it runs, so that `open` knows whether to.
pub fn lock_path(options: &Options) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    dir.join(format!("app-windows-{}.lock", options.prefix))
}

/// Starts the app `id`. With none, the guest opens the file as it would.
pub fn open(options: &Options, id: &str, file: Option<&str>) -> Result<(), String> {
    let (_, link, mut reader) = options.waiting(link::connect)?;
    link.send(Message::Launch(Launch::new(id, file)));
    // The guest says nothing when the app starts, and an error at once
    // when it cannot; a moment is enough to tell.
    let socket = reader.get_ref().get_ref();
    let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
    if let Ok(Message::Error(e)) = protocol::read(&mut reader) {
        return Err(e.message);
    }
    drop(link);
    let lock = std::fs::File::create(lock_path(options)).map_err(|e| e.to_string())?;
    if lock.try_lock().is_err() {
        // Something already shows the guest's windows; the app's will come.
        return Ok(());
    }
    drop(lock);
    show(options)
}
