//! Starts WebKit on this thread, and beside it the threads its page or
//! window needs.

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use crossbeam_channel::Sender;
use tracing::info;

use crate::{
    args::Args,
    background, captive,
    instance::{listen, listener},
    lang, stopped, Error, Stop, ADBLOCK_STATE,
};
use danube_engine as engine;
use danube_shared::{config::Settings, downloads, waker, Command, Commands, Events};
use danube_window as window;
use danube_window::derisk;

/// One page as derisk's desktop background, until derisk stops it.
pub(super) fn show_page(
    page: &background::Page,
    home: &Path,
    settings: Settings,
) -> Result<ExitCode, Error> {
    let (commands, inbox) = Commands::channel(engine::wake);
    let (events, outbox) = Events::channel(commands.clone());

    let out = background::take_stdout()
        .map_err(|e| Error::Background(format!("cannot keep stdout for the frames: {e}")))?;
    let options = engine::Options {
        profile: None,
        adblock: Some(PathBuf::from(ADBLOCK_STATE).join("webkit")),
        filter_cache: home.join(".cache/danube/content-filters"),
        permissions: None,
        downloads: engine::Folders::downloads().unwrap_or_else(|| home.join("Downloads")),
        aria2: None,
        settings,
        open: vec![page.uri.clone()],
        extensions: None,
        muted: true,
    };
    let shown = thread::scope(|s| {
        // The events' channel closes with this thread, not after WebKit.
        let commands = &commands;
        let pump = s.spawn(move || background::run(commands, &outbox, page, out));
        engine::run(inbox, events, options);
        pump.join().unwrap_or(Ok(()))
    });
    shown.map(|()| ExitCode::SUCCESS).map_err(Error::NotShown)
}

/// The browser's window, or the captive portal's, until it closes.
pub(super) fn open_window(
    args: &Args,
    home: &Path,
    instance: &Path,
    settings: Settings,
) -> Result<ExitCode, Error> {
    let (commands, inbox) = Commands::channel(engine::wake);
    let (mut events, outbox) = Events::channel(commands.clone());

    // Each event WebKit sends wakes the window, which waits on `woken`.
    let (waker, woken) = waker::Waker::channel();
    events.attach(waker);

    // The captive portal's window keeps nothing and loads nothing of the
    // person's: a throwaway profile, no content blockers, no remembered
    // permissions, no extensions. It opens the check URL, which the portal
    // intercepts, unless told what to open.
    let full = !args.captive;
    // aria2's thread and its channel, unless the settings leave downloads
    // to WebKit. The engine holds the only sender, so the thread ends,
    // and aria2 with it, when WebKit stops.
    let (aria2, aria2_requests) = if settings.aria2 {
        let (tx, rx) = crossbeam_channel::bounded(64);
        (Some(tx), Some(rx))
    } else {
        (None, None)
    };
    let split = downloads::connections(settings.connections);
    let open = if args.captive && args.uris.is_empty() {
        vec![captive::CHECK_URL.to_owned()]
    } else {
        args.uris.clone()
    };
    let options = engine::Options {
        profile: full.then(|| (home.join(".local/share/danube"), home.join(".cache/danube"))),
        adblock: full.then(|| PathBuf::from(ADBLOCK_STATE).join("webkit")),
        filter_cache: home.join(".cache/danube/content-filters"),
        permissions: full.then(|| home.join(".config/danube/permissions")),
        downloads: engine::Folders::downloads().unwrap_or_else(|| home.join("Downloads")),
        aria2,
        settings,
        open,
        extensions: full.then(|| engine::ExtensionOptions {
            home: home.to_path_buf(),
            lang: lang(),
        }),
        muted: false,
    };
    let listener = (!args.captive).then(|| listener(instance)).flatten();

    // The senders of the helper threads' stop channels; dropped when
    // WebKit has stopped, which ends the threads.
    let (stop_recheck, stop_listen): ((Sender<Infallible>, Stop), (Sender<Infallible>, Stop)) =
        (crossbeam_channel::bounded(0), crossbeam_channel::bounded(0));
    let stops = (stop_recheck.0, stop_listen.0);

    let result = thread::scope(|s| {
        let (updates, menus) = crossbeam_channel::bounded(8);
        let window = {
            let commands = commands.clone();
            let captive = args.captive;
            thread::Builder::new()
                .name("window".into())
                .spawn_scoped(s, move || {
                    let result = window::Wiring {
                        commands: commands.clone(),
                        events: outbox,
                        woken,
                        updates,
                        captive,
                    }
                    .run()
                    .map_err(Error::Window);
                    // The window is gone: so is WebKit.
                    commands.send(Command::Quit);
                    result
                })
                .expect("a thread can start")
        };
        if args.captive {
            // The window closes by itself once the network lets traffic
            // through.
            let stop = stop_recheck.1;
            let commands = &commands;
            s.spawn(move || {
                while !stopped(&stop, Duration::from_secs(3)) {
                    if captive::check() == captive::Verdict::Online {
                        info!("signed in to the network");
                        commands.send(Command::Quit);
                        return;
                    }
                }
            });
        }
        if let Some(listener) = &listener {
            let stop = stop_listen.1;
            let commands = &commands;
            s.spawn(move || listen(listener, commands, &stop));
        }
        if !args.captive {
            let commands = &commands;
            s.spawn(move || derisk::run(commands, &menus));
        }
        if let Some(requests) = aria2_requests {
            let commands = &commands;
            thread::Builder::new()
                .name("aria2".into())
                .spawn_scoped(s, move || downloads::run(requests, commands, split))
                .expect("a thread can start");
        }

        engine::run(inbox, events, options);
        // WebKit stopped (last tab closed, or the window closed): the
        // window sees `Quit` and closes, the rest see their stop channels
        // disconnect; the scope waits for all of them.
        drop(stops);
        window.join().unwrap_or(Ok(()))
    });
    let _ = std::fs::remove_file(instance);
    result.map(|()| ExitCode::SUCCESS)
}
