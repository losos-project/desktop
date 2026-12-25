//! Each guest window as a window of this desktop.
//!
//! A guest window becomes an xdg toplevel whose app id is `<prefix>.<app>`,
//! the name of the desktop entry `entries` wrote for its app, so the desktop
//! files it under that app's icon and name. A guest's menus, tooltips and
//! panels become xdg popups placed at their offset from the window they
//! belong to. Each picture is copied into shared memory and shown at the
//! guest window's size in this desktop's logical pixels through a viewport,
//! whatever its scale on the guest.
//!
//! The windows carry no title bar of their own: the guest draws its own,
//! and dragging it moves the window here (`Moving`). A size the desktop
//! gives a window (tiling, maximizing) is asked of the guest. Under derisk,
//! a new window floats while the guest resizes it to its tile, and is tiled
//! once it has that size; one the guest will not resize stays floating.
//! Until the
//! guest's window has that size, which a dialog or a fixed-size window
//! never does, the picture keeps its shape in the middle of it.
//!
//! Input goes back in the guest window's own points. Keys go by their Linux
//! code with the text this desktop's layout types with them; held keys
//! repeat at this desktop's rate. The clipboard's text goes both ways.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use app_windows_protocol::AppInfo;
use smithay_client_toolkit::{
    compositor::CompositorState,
    data_device_manager::{
        data_device::DataDevice, data_source::CopyPasteSource, DataDeviceManagerState,
    },
    output::OutputState,
    reexports::{
        calloop::LoopHandle,
        client::{
            protocol::{wl_keyboard::WlKeyboard, wl_seat::WlSeat, wl_surface::WlSurface},
            QueueHandle,
        },
        protocols::wp::viewporter::client::wp_viewporter::WpViewporter,
    },
    registry::{RegistryState, SimpleGlobal},
    seat::{pointer::ThemedPointer, SeatState},
    shell::xdg::XdgShell,
    shm::{slot::SlotPool, Shm},
};

use crate::derisk::Bridge;
use crate::frames::Frames;
use crate::link::Link;

use pointer::Press;
use shown::Shown;

pub use run::show;

mod buffers;
mod change;
mod clipboard;
mod configure;
mod draw;
mod events;
mod globals;
mod keyboard;
mod open;
mod pointer;
mod run;
mod seat;
mod shown;

pub struct Options {
    /// Goes before each app's id to make its windows' app id.
    pub prefix: String,
    /// Whether the guest going away ends this program. A recording played
    /// back stays on its last pictures instead, to be looked at.
    pub exit_when_lost: bool,
    /// Called with the guest's apps whenever it lists them.
    pub on_apps: AppsListed,
}

pub type AppsListed = Box<dyn FnMut(&[AppInfo])>;

struct App {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    xdg: XdgShell,
    shm: Shm,
    viewporter: SimpleGlobal<WpViewporter, 1>,
    data: Option<DataDeviceManagerState>,
    pool: SlotPool,
    qh: QueueHandle<App>,
    handle: LoopHandle<'static, App>,

    link: Link,
    frames: Arc<Frames>,
    options: Options,
    bridge: Option<Bridge>,
    windows: HashMap<u32, Shown>,
    /// Popups the desktop dismissed, gone here while the guest closes them.
    dismissed: HashSet<u32>,

    seat: Option<WlSeat>,
    keyboard: Option<WlKeyboard>,
    pointer: Option<ThemedPointer>,
    device: Option<DataDevice>,
    /// Which window has the keyboard, and the serial it came with.
    focus: Option<(u32, u32)>,
    under_pointer: Option<u32>,
    held_keys: HashSet<u32>,
    modifiers: u32,
    press: Option<Press>,
    /// The guest was already told of a release when its window started
    /// moving here; the real one, if it comes, is not passed on.
    swallow_release: bool,

    /// The clipboard's text as last sent or received, shared with the
    /// threads that read offers, so nothing goes back where it came from.
    clipboard: Arc<Mutex<Option<String>>>,
    /// The guest's clipboard waiting for this desktop to take it, which it
    /// does only from a window with the keyboard.
    offer_pending: bool,
    source: Option<CopyPasteSource>,

    lost: Option<String>,
}

impl App {
    fn by_surface(&self, surface: &WlSurface) -> Option<u32> {
        self.windows
            .values()
            .find(|s| s.surface() == surface)
            .map(|s| s.info.window)
    }
}
