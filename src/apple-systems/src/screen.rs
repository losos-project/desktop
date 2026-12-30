//! A system's screen as a window of this desktop. The mouse is a finger on
//! it, and a Mac's mouse on a Mac's, and the keyboard is the system's own. Closing the window leaves the
//! system running.

use std::{
    os::unix::net::UnixStream,
    sync::{Arc, Mutex},
};

use smithay_client_toolkit::{
    compositor::CompositorState,
    output::OutputState,
    reexports::{
        calloop::EventLoop,
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, QueueHandle,
            globals::registry_queue_init,
            protocol::{wl_keyboard::WlKeyboard, wl_pointer::WlPointer},
        },
        protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    registry::{RegistryState, SimpleGlobal},
    seat::SeatState,
    shell::{
        WaylandSurface as _,
        xdg::{
            XdgShell,
            window::{Window, WindowDecorations},
        },
    },
    shm::{Shm, slot::SlotPool},
};

use crate::{
    panel::{Input, Picture},
    system::System,
};

mod draw;
mod globals;
mod keys;
mod pointer;
mod seat;
mod talk;

use keys::Typing;
use pointer::Pointing;

/// Whose turn it is to draw.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Turn {
    /// The desktop has not said how large the window is.
    Unplaced,
    /// The desktop has not asked for the next picture yet.
    Desktop,
    Window,
}

/// The window, and the system behind it.
pub struct Screen {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    viewporter: SimpleGlobal<WpViewporter, 1>,
    desktop: QueueHandle<Self>,
    window: Window,
    viewport: Option<WpViewport>,
    keyboard: Option<WlKeyboard>,
    pointer: Option<WlPointer>,
    typing: Typing,

    system: UnixStream,
    /// The newest picture that is not drawn yet. The window may be slower
    /// than the system, so older ones are dropped.
    newest: Arc<Mutex<Option<Picture>>>,
    shown: Picture,
    /// The window's size, in the desktop's pixels.
    size: (u32, u32),
    turn: Turn,
    is_on: bool,
    pointing: Pointing,
    is_over: bool,
}

impl Screen {
    /// Shows `system`'s screen until its window is closed.
    pub fn show(system: System, served: UnixStream) -> Result<(), String> {
        let connection = Connection::connect_to_env()
            .map_err(|error| format!("no Wayland desktop to show a window on: {error}"))?;
        let mut events: EventLoop<Self> =
            EventLoop::try_new().map_err(|error| error.to_string())?;
        let mut screen = Self::open(system, served, &connection, &events)?;
        if matches!(screen.typing, Typing::Keyboard) {
            screen.say(Input::Keyboard);
        }
        while !screen.is_over {
            events
                .dispatch(None, &mut screen)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn open(
        system: System,
        served: UnixStream,
        connection: &Connection,
        events: &EventLoop<Self>,
    ) -> Result<Self, String> {
        let (globals, queue) =
            registry_queue_init(connection).map_err(|error| error.to_string())?;
        let desktop: QueueHandle<Self> = queue.handle();
        WaylandSource::new(connection.clone(), queue)
            .insert(events.handle())
            .map_err(|error| error.to_string())?;
        let compositor = CompositorState::bind(&globals, &desktop)
            .map_err(|error| format!("wl_compositor: {error}"))?;
        let shell =
            XdgShell::bind(&globals, &desktop).map_err(|error| format!("xdg_wm_base: {error}"))?;
        let shm = Shm::bind(&globals, &desktop).map_err(|error| format!("wl_shm: {error}"))?;
        let pool = SlotPool::new(1 << 22, &shm).map_err(|error| error.to_string())?;
        let viewporter = SimpleGlobal::<WpViewporter, 1>::bind(&globals, &desktop)
            .map_err(|error| format!("wp_viewporter: {error}"))?;

        let surface = compositor.create_surface(&desktop);
        let viewport = viewporter
            .get()
            .ok()
            .map(|viewporter| viewporter.get_viewport(&surface, &desktop, ()));
        let window = shell.create_window(surface, WindowDecorations::RequestServer, &desktop);
        window.set_title(system.name());
        window.set_app_id(format!("org.losos.{}", system.key()));
        window.commit();

        let newest = Arc::default();
        Self::listen(&served, &newest, events)?;
        Ok(Self {
            registry: RegistryState::new(&globals),
            seats: SeatState::new(&globals, &desktop),
            outputs: OutputState::new(&globals, &desktop),
            shm,
            pool,
            viewporter,
            desktop,
            window,
            viewport,
            keyboard: None,
            pointer: None,
            typing: Typing::on(system),
            system: served,
            newest,
            shown: Picture::default(),
            size: Self::first_size(system),
            turn: Turn::Unplaced,
            is_on: true,
            pointing: Pointing::on(system),
            is_over: false,
        })
    }

    /// The screen in the points its system lays it out in, and a watch's,
    /// which are few, in its pixels.
    const fn first_size(system: System) -> (u32, u32) {
        match system {
            System::Ios => (390, 844),
            System::Ipados => (744, 1133),
            System::Watchos => (352, 430),
            System::Tvos | System::MacosArm64 => (1280, 720),
            System::Homeview => (544, 544),
        }
    }
}
