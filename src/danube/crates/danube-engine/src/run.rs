//! Starting WebKit, and running it until the window closes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use crossbeam_channel::Receiver;
use tracing::{info, warn};

use super::downloads::{watch_download, Downloads};
use super::filters::{reload_filters, Filters};
use super::{emit, try_with, wake, Engine, Options, ENGINE, LINK};
use crate::{gpc::Gpc, notify::Notifier, portal::FileChooser, runtime::Runtime};
use danube_shared::{library::Library, permissions, Command, Event, Events};
use danube_webkit::{self, Display, FilterStore, MainLoop, NetworkSession, WebContext};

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

    let notifier = Notifier::new();
    let session = open_session(&options, &notifier);

    // No popups a page opens by itself. Without developer tools, a page's
    // console (and an extension's frame in it) is only seen on stdout,
    // when danube::engine traces.
    let settings = danube_webkit::Settings::new(false, tracing::enabled!(tracing::Level::TRACE));
    settings.set_application("Danube", env!("CARGO_PKG_VERSION"));

    let pasted = watch_clipboard(&display);
    let filters = options
        .adblock
        .as_deref()
        .map(|dir| start_filters(dir, &options.filter_cache));

    // What every web process is given before the first starts: the files
    // a page uploads, and the Global Privacy Control signal.
    let context = WebContext::global();
    FileChooser::share_documents(&context);
    if options.settings.gpc {
        Gpc::enable(&context);
    }

    // The runtime before the engine: its views come from the same display
    // and session.
    let extensions = options
        .extensions
        .map(|o| Runtime::new(o, &display, &session));

    let library = Rc::new(RefCell::new(Library::open(
        options.profile.as_ref().map(|(data, _)| data.as_path()),
    )));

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

    open_first(&options.open, &options.settings.home);
    // Commands the window sent before the engine existed.
    wake();

    info!("WebKit is up");
    main_loop.run();

    emit(Event::Quit);
    // Dropping the channels: senders of commands see WebKit is gone.
    ENGINE.with(|e| e.borrow_mut().take());
    LINK.with(|l| l.borrow_mut().take());
}

/// The network session: the profile's, or one that ends with the process.
fn open_session(options: &Options, notifier: &Rc<RefCell<Notifier>>) -> NetworkSession {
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
    let (dir, notes) = (options.downloads.clone(), notifier.clone());
    session.on_download_started(move |_, download| watch_download(download, &dir, &notes));
    session
}

/// Hands the window the text a page copies; what the window itself last
/// pasted is kept in the cell this returns, and not taken for a copy.
fn watch_clipboard(display: &Display) -> Rc<RefCell<Option<String>>> {
    let pasted: Rc<RefCell<Option<String>>> = Rc::default();
    let ours = pasted.clone();
    display.clipboard().on_change(move |clipboard| {
        let Some(text) = clipboard.text() else { return };
        if ours.borrow().as_deref() != Some(text.as_str()) {
            emit(Event::Copied(text));
        }
    });
    pasted
}

/// Loads the content blockers in `dir`, and again whenever they change.
fn start_filters(dir: &Path, cache: &Path) -> Rc<RefCell<Filters>> {
    let _ = std::fs::create_dir_all(cache);
    let filters = Rc::new(RefCell::new(Filters {
        managers: HashMap::new(),
        loaded_sets: Vec::new(),
        store: FilterStore::new(cache),
        dir: dir.to_path_buf(),
        stamp: None,
        current: Vec::new(),
    }));
    reload_filters(&filters);
    // losos-adblock compiles daily; a minute is soon enough to pick up a
    // new compile, and costs one stat.
    let timer = filters.clone();
    danube_webkit::timeout_add(60_000, move || {
        reload_filters(&timer);
        true
    });
    filters
}

/// Opens a tab for each of `addresses`, or the home page when there are
/// none, and shows the first.
fn open_first(addresses: &[String], home: &str) {
    try_with(|e| {
        let Some((first, others)) = addresses.split_first() else {
            let id = e.open(Some(home), None);
            e.activate(id);
            return;
        };
        let id = e.open(Some(first), None);
        e.activate(id);
        for uri in others {
            e.open(Some(uri), None);
        }
    });
}
