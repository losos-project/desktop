//! Connecting to the desktop, and the loop that shows the guest's windows
//! until it goes away.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_windows_protocol::Message;
use smithay_client_toolkit::{
    compositor::CompositorState,
    data_device_manager::DataDeviceManagerState,
    output::OutputState,
    reexports::{
        calloop::{
            channel::{self, Sender},
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        calloop_wayland_source::WaylandSource,
        client::{globals::registry_queue_init, Connection},
    },
    registry::{RegistryState, SimpleGlobal},
    seat::SeatState,
    shell::xdg::XdgShell,
    shm::{slot::SlotPool, Shm},
};

use super::{App, Options};
use crate::derisk;
use crate::frames::Frames;
use crate::link::Link;
use crate::stream::Event;
use crate::used::Used;

/// How often the guest is asked for its apps again, for ones installed
/// since: often enough that a new app shows up soon, rarely enough that
/// reading every app's icon on the guest costs nothing to speak of.
const APPS_EVERY: Duration = Duration::from_mins(5);

/// Shows the guest's windows until it goes away.
///
/// `start` is handed the mailbox and the sink once there is a desktop to
/// show on, and starts whatever reads the guest into them.
pub fn show(
    link: Link,
    options: Options,
    start: impl FnOnce(Arc<Frames>, crate::stream::Sink),
) -> Result<(), String> {
    let conn = Connection::connect_to_env()
        .map_err(|e| format!("no Wayland desktop to show windows on: {e}"))?;
    let (globals, queue) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<App> = EventLoop::try_new().map_err(|e| e.to_string())?;
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), queue)
        .insert(handle.clone())
        .map_err(|e| e.to_string())?;

    let compositor =
        CompositorState::bind(&globals, &qh).map_err(|e| format!("wl_compositor: {e}"))?;
    let xdg = XdgShell::bind(&globals, &qh).map_err(|e| format!("xdg_wm_base: {e}"))?;
    let shm = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm: {e}"))?;
    let pool = SlotPool::new(1 << 22, &shm).map_err(|e| e.to_string())?;

    let (tx, rx) = channel::channel::<Event>();
    handle
        .insert_source(rx, |event, (), app: &mut App| {
            if let channel::Event::Msg(event) = event {
                app.event(event);
            }
        })
        .map_err(|e| e.to_string())?;
    let frames = Arc::new(Frames::default());
    let tx: Mutex<Sender<Event>> = Mutex::new(tx);
    start(
        frames.clone(),
        Arc::new(move |e| drop(tx.lock().unwrap().send(e))),
    );

    let mut app = App {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        viewporter: SimpleGlobal::bind(&globals, &qh).map_err(|e| e.to_string())?,
        data: DataDeviceManagerState::bind(&globals, &qh).ok(),
        compositor,
        xdg,
        shm,
        pool,
        qh,
        handle,
        bridge: derisk::connect(link.clone()),
        link,
        frames,
        options,
        windows: HashMap::new(),
        dismissed: HashSet::new(),
        seat: None,
        keyboard: None,
        pointer: None,
        device: None,
        focus: None,
        under_pointer: None,
        held_keys: HashSet::new(),
        modifiers: 0,
        press: None,
        swallow_release: false,
        clipboard: Arc::default(),
        offer_pending: false,
        source: None,
        lost: None,
    };
    app.link.send(Message::Watch);
    app.handle
        .insert_source(Timer::immediate(), |_, (), app: &mut App| {
            app.link.send(Message::ListApps);
            TimeoutAction::ToDuration(APPS_EVERY)
        })
        .map_err(|e| e.to_string())?;
    let mut used = Used::of(&app.options.prefix);
    loop {
        event_loop
            .dispatch(None, &mut app)
            .map_err(|e| e.to_string())?;
        used.while_open(!app.windows.is_empty());
        if let Some(why) = app.lost.take() {
            if app.options.exit_when_lost {
                return Err(why);
            }
            eprintln!("app-windows: {why}; the windows stay as they were");
        }
    }
}
