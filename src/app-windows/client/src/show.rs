//! Showing windows on this desktop: a guest's live, or a recording's.

use std::path::Path;
use std::sync::Arc;
use std::thread;

use crate::apps::{lock_path, sync};
use crate::options::Options;
use crate::{connect_waiting, link, stream, wayland};

pub fn show(options: &Options) -> Result<(), String> {
    let lock = std::fs::File::create(lock_path(options)).map_err(|e| e.to_string())?;
    if lock.try_lock().is_err() {
        return Err(format!("{}'s windows are already shown here", options.name));
    }
    let (welcome, link, reader) = connect_waiting(options)?;
    eprintln!(
        "app-windows: showing {}'s windows ({}), video encoded in {}",
        welcome.name, welcome.system, welcome.encoder
    );
    if !welcome.missing.is_empty() {
        eprintln!(
            "app-windows: {} still has to allow this in its System Settings: {}",
            welcome.name,
            welcome.missing.join(", ")
        );
    }
    let hardware = options.hardware;
    let reading = link.clone();
    let sync_options = options.clone();
    let shown = wayland::Options {
        prefix: options.prefix.clone(),
        exit_when_lost: true,
        on_apps: Box::new(move |apps| sync(&sync_options, apps)),
    };
    let result = wayland::show(link, shown, move |frames, sink| {
        thread::Builder::new()
            .name("read".into())
            .spawn(move || {
                let options = stream::Options {
                    hardware,
                    recording: None,
                    every_picture: false,
                };
                stream::run(reader, reading, options, &frames, Arc::default(), &sink);
            })
            .expect("spawning the reader");
    });
    drop(lock);
    result
}

pub fn replay(options: &Options, file: &Path, speed: f64) -> Result<(), String> {
    let source =
        stream::Replay::open(file, speed).map_err(|e| format!("{}: {e}", file.display()))?;
    let link = link::Link::detached();
    let reading = link.clone();
    let hardware = options.hardware;
    // The recorded guest's apps go in the app grid, as `show` puts a live
    // guest's there.
    let sync_options = options.clone();
    let shown = wayland::Options {
        prefix: options.prefix.clone(),
        exit_when_lost: false,
        on_apps: Box::new(move |apps| sync(&sync_options, apps)),
    };
    wayland::show(link, shown, move |frames, sink| {
        thread::spawn(move || {
            let options = stream::Options {
                hardware,
                recording: None,
                every_picture: true,
            };
            stream::run(source, reading, options, &frames, Arc::default(), &sink);
        });
    })
}
