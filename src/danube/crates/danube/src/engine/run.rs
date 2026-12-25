//! Starting WebKit, and running it until the window closes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use crossbeam_channel::Receiver;
use tracing::{info, warn};

use super::downloads::{watch_download, Downloads};
use super::filters::{reload_filters, Filters};
use super::{emit, try_with, wake, Engine, Options, ENGINE, LINK};
use crate::extensions::runtime::Runtime;
use crate::library::Library;
use crate::notify::Notifier;
use crate::permissions;
use crate::portal::FileChooser;
use crate::shared::{Command, Event, Events};
use crate::webkit::{self, Display, FilterStore, MainLoop, NetworkSession, WebContext};

/// Runs WebKit until the window closes or asks it to quit.
pub fn run(commands: Receiver<Command>, events: Events, options: Options) {
    LINK.with(|l| *l.borrow_mut() = Some(events));

    let display = match Display::headless() {
        Ok(display) => display,
        Err(error) => {
            warn!(error, "cannot connect WPE's headless display");
            return;
        }
    };

    let session = match &options.profile {
        Some((data, cache)) => NetworkSession::persistent(data, cache),
        None => NetworkSession::ephemeral(),
    };
    // Tracking prevention: third-party cookies and storage are cut off
    // for sites that only ever appear as trackers.
    session.set_itp_enabled(true);
    // No keyring: the sandbox has no Secret Service to talk to, and a
    // password manager extension keeps passwords.
    session.set_persistent_credential_storage_enabled(false);
    let notifier = Notifier::new();
    let (dir, notes) = (options.downloads.clone(), notifier.clone());
    session.on_download_started(move |_, download| watch_download(download, &dir, &notes));

    // No popups a page opens by itself. Without developer tools, a page's
    // console (and an extension's frame in it) is only seen on stdout,
    // when danube::engine traces.
    let settings = webkit::Settings::new(false, tracing::enabled!(tracing::Level::TRACE));
    settings.set_application("Danube", env!("CARGO_PKG_VERSION"));

    let pasted = Rc::new(RefCell::new(None));
    let ours = pasted.clone();
    display.clipboard().on_change(move |clipboard| {
        let Some(text) = clipboard.text() else { return };
        if ours.borrow().as_deref() != Some(text.as_str()) {
            emit(Event::Copied(text));
        }
    });

    let filters = options.adblock.as_ref().map(|dir| {
        let _ = std::fs::create_dir_all(&options.filter_cache);
        let filters = Rc::new(RefCell::new(Filters {
            managers: HashMap::new(),
            loaded_sets: Vec::new(),
            store: FilterStore::new(&options.filter_cache),
            dir: dir.clone(),
            stamp: None,
            current: Vec::new(),
        }));
        reload_filters(&filters);
        // losos-adblock compiles daily; a minute is soon enough to pick
        // up a new compile, and costs one stat.
        let timer = filters.clone();
        webkit::timeout_add(60_000, move || {
            reload_filters(&timer);
            true
        });
        filters
    });

    // What every web process is given before the first starts: the files
    // a page uploads, and the Global Privacy Control signal.
    WebContext::default().share_documents();
    if options.settings.gpc {
        webkit::gpc::Gpc::enable(&WebContext::default());
    }

    // The runtime before the engine: its views come from the same display
    // and session.
    let extensions = options
        .extensions
        .map(|o| Runtime::new(o, &display, &session));

    let library = Rc::new(RefCell::new(Library::open(options.profile.as_ref().map(|(data, _)| data.as_path()))));

    let engine = Engine {
        commands,
        main_loop: MainLoop::new(),
        display,
        session,
        settings,
        filters,
        tabs: Vec::new(),
        active: None,
        next_tab: 1,
        size: (800, 600, 1.0),
        focused: true,
        shown: true,
        muted: options.muted,
        modifiers: 0,
        buttons: 0,
        pointer: (0.0, 0.0),
        pending: HashMap::new(),
        next_permission: 1,
        permissions: permissions::Store::open(options.permissions.clone()),
        keys: HashMap::new(),
        next_key: 1,
        home: options.settings.home.clone(),
        started: Instant::now(),
        pasted,
        extensions,
        tab_changes: Vec::new(),
        downloads: Downloads {
            dir: options.downloads.clone(),
            aria2: options.aria2,
            held: HashMap::new(),
            webkit_only: HashMap::new(),
        },
        notifier,
        chooser: FileChooser::new(),
        library,
    };
    engine.library_changed();
    let main_loop = engine.main_loop.clone();
    ENGINE.with(|e| *e.borrow_mut() = Some(engine));

    let open = if options.open.is_empty() {
        vec![options.settings.home.clone()]
    } else {
        options.open.clone()
    };
    try_with(|e| {
        for (n, uri) in open.iter().enumerate() {
            let id = e.open(Some(uri), None);
            if n == 0 {
                e.activate(id);
            }
        }
    });
    // Commands the window sent before the engine existed.
    wake();

    info!("WebKit is up");
    main_loop.run();

    emit(Event::Quit);
    // Dropping the channels: senders of commands see WebKit is gone.
    ENGINE.with(|e| e.borrow_mut().take());
    LINK.with(|l| l.borrow_mut().take());
}
