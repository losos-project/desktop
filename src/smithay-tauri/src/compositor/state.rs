use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Child,
    sync::mpsc::Sender,
    time::Instant,
};

use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{Seat, SeatState},
    reexports::{
        calloop::{EventLoop, LoopSignal},
        wayland_server::{
            Display, DisplayHandle,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
        },
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::{
        compositor::{CompositorClientState, CompositorState, with_states},
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::xdg::{XdgShellState, XdgToplevelSurfaceData},
        shm::ShmState,
    },
};

use super::Config;
use super::headless::Headless;
use crate::ipc::{Command, Event, OutputInfo, WindowInfo, encode_line};
use crate::layout::{Rect, tile, work_area};

/// What a client connection is to the compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClientRole {
    /// The desktop shell, connected through the socketpair the compositor
    /// made for it.
    Shell,
    /// Anything that connected to the public socket.
    #[default]
    Normal,
}

/// Per-client data.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
    pub role: ClientRole,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// A window the compositor manages: every toplevel except the shell's.
pub struct Managed {
    pub id: u64,
    pub window: Window,
    pub last: Option<WindowInfo>,
}

/// The backend's part of the state.
pub enum BackendData {
    Headless(Box<Headless>),
    Winit,
    /// Before a backend is set up.
    None,
}

/// The compositor state, Smithay's and ours.
pub struct State {
    pub start_time: Instant,
    pub socket_name: OsString,
    pub ipc_path: PathBuf,
    pub display_handle: DisplayHandle,
    pub space: Space<Window>,
    pub loop_signal: LoopSignal,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<State>,
    pub data_device_state: DataDeviceState,
    pub popups: PopupManager,
    pub seat: Seat<State>,

    pub shell: Option<Window>,
    pub shell_mapped: bool,
    pub windows: Vec<Managed>,
    next_id: u64,
    pub reserve_left: i32,
    pub gap: i32,
    pub subscribers: Vec<Sender<String>>,
    /// Set when a window's title, app id, geometry or focus may have moved;
    /// the loop publishes `window_changed` once per dispatch.
    pub changes_pending: bool,
    pub backend: BackendData,
    children: Vec<Child>,
}

impl State {
    pub fn new(
        display: &Display<State>,
        event_loop: &EventLoop<'static, State>,
        socket_name: OsString,
        ipc_path: PathBuf,
        config: &Config,
    ) -> Self {
        let dh = display.handle();
        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
        let mut seat_state = SeatState::new();
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "seat0");
        if let Err(err) = seat.add_keyboard(Default::default(), 200, 25) {
            tracing::warn!(?err, "no keyboard: the default keymap failed to compile");
        }
        seat.add_pointer();

        Self {
            start_time: Instant::now(),
            socket_name,
            ipc_path,
            display_handle: dh,
            space: Space::default(),
            loop_signal: event_loop.get_signal(),
            compositor_state,
            xdg_shell_state,
            shm_state,
            output_manager_state,
            seat_state,
            data_device_state,
            popups: PopupManager::default(),
            seat,
            shell: None,
            shell_mapped: false,
            windows: Vec::new(),
            next_id: 1,
            reserve_left: config.reserve_left,
            gap: config.gap,
            subscribers: Vec::new(),
            changes_pending: false,
            backend: BackendData::None,
            children: Vec::new(),
        }
    }

    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        self.space.element_under(pos).and_then(|(window, location)| {
            window
                .surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, p)| (s, (p + location).to_f64()))
        })
    }

    pub fn allocate_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Sends an event line to every subscriber, dropping the ones that left.
    pub fn emit(&mut self, event: Event) {
        let line = match encode_line(&event) {
            Ok(line) => line,
            Err(err) => {
                tracing::warn!(%err, "could not encode an event");
                return;
            }
        };
        self.subscribers.retain(|tx| tx.send(line.clone()).is_ok());
    }

    pub fn is_shell_surface(&self, surface: &WlSurface) -> bool {
        self.shell
            .as_ref()
            .and_then(Window::toplevel)
            .is_some_and(|t| t.wl_surface() == surface)
    }

    pub fn managed_by_surface(&self, surface: &WlSurface) -> Option<u64> {
        self.windows
            .iter()
            .find(|m| m.window.toplevel().is_some_and(|t| t.wl_surface() == surface))
            .map(|m| m.id)
    }

    fn focused_surface(&self) -> Option<WlSurface> {
        self.seat.get_keyboard().and_then(|k| k.current_focus())
    }

    pub fn window_info(&self, m: &Managed) -> WindowInfo {
        let (app_id, title) = m
            .window
            .toplevel()
            .map(|t| {
                with_states(t.wl_surface(), |states| {
                    states
                        .data_map
                        .get::<XdgToplevelSurfaceData>()
                        .and_then(|data| data.lock().ok().map(|d| (d.app_id.clone(), d.title.clone())))
                        .unwrap_or_default()
                })
            })
            .unwrap_or_default();
        let geo = self.space.element_geometry(&m.window).unwrap_or_default();
        let focused = match (self.focused_surface(), m.window.toplevel()) {
            (Some(focus), Some(t)) => &focus == t.wl_surface(),
            _ => false,
        };
        WindowInfo {
            id: m.id,
            app_id,
            title,
            focused,
            x: geo.loc.x,
            y: geo.loc.y,
            width: geo.size.w,
            height: geo.size.h,
        }
    }

    pub fn windows_info(&self) -> Vec<WindowInfo> {
        self.windows.iter().map(|m| self.window_info(m)).collect()
    }

    /// Emits `window_changed` for every managed window whose reported state
    /// moved since it was last sent.
    pub fn publish_changes(&mut self) {
        if !std::mem::take(&mut self.changes_pending) {
            return;
        }
        let infos: Vec<WindowInfo> = self.windows_info();
        let mut changed = Vec::new();
        for (m, info) in self.windows.iter_mut().zip(infos) {
            if m.last.as_ref() != Some(&info) {
                m.last = Some(info.clone());
                changed.push(info);
            }
        }
        for window in changed {
            self.emit(Event::WindowChanged { window });
        }
    }

    pub fn output_rect(&self) -> Option<Rect> {
        let output = self.space.outputs().next()?;
        let geo = self.space.output_geometry(output)?;
        Some(Rect {
            x: geo.loc.x,
            y: geo.loc.y,
            w: geo.size.w,
            h: geo.size.h,
        })
    }

    /// Places the shell over the whole output and tiles the managed windows
    /// in the work area beside the shell's reserved strip.
    pub fn retile(&mut self) {
        let Some(output) = self.output_rect() else {
            return;
        };
        if let Some(shell) = self.shell.clone() {
            if let Some(toplevel) = shell.toplevel() {
                toplevel.with_pending_state(|s| s.size = Some((output.w, output.h).into()));
                if toplevel.is_initial_configure_sent() {
                    toplevel.send_pending_configure();
                }
            }
            self.space.map_element(shell, (output.x, output.y), false);
        }
        let area = work_area(output, self.reserve_left);
        let rects = tile(area, self.windows.len(), self.gap);
        let windows: Vec<Window> = self.windows.iter().map(|m| m.window.clone()).collect();
        for (window, rect) in windows.into_iter().zip(rects) {
            if let Some(toplevel) = window.toplevel() {
                toplevel.with_pending_state(|s| s.size = Some((rect.w, rect.h).into()));
                if toplevel.is_initial_configure_sent() {
                    toplevel.send_pending_configure();
                }
            }
            self.space.map_element(window, (rect.x, rect.y), false);
        }
        self.changes_pending = true;
        // map_element raises; keep the shell at the bottom of the stack.
        self.raise_managed();
    }

    pub fn raise_managed(&mut self) {
        let focused = self.focused_surface();
        let windows: Vec<Window> = self.windows.iter().map(|m| m.window.clone()).collect();
        let mut top = None;
        for window in windows {
            let is_focused = match (&focused, window.toplevel()) {
                (Some(f), Some(t)) => f == t.wl_surface(),
                _ => false,
            };
            if is_focused {
                top = Some(window);
            } else {
                self.space.raise_element(&window, false);
            }
        }
        if let Some(window) = top {
            self.space.raise_element(&window, false);
        }
    }

    pub fn focus_window(&mut self, id: u64) -> Result<(), String> {
        let window = self
            .windows
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.window.clone())
            .ok_or_else(|| format!("no window {id}"))?;
        let surface = window
            .toplevel()
            .map(|t| t.wl_surface().clone())
            .ok_or_else(|| format!("window {id} is not an xdg toplevel"))?;
        self.space.raise_element(&window, true);
        for m in &self.windows {
            if m.id != id {
                m.window.set_activated(false);
            }
            if let Some(t) = m.window.toplevel() {
                if t.is_initial_configure_sent() {
                    t.send_pending_configure();
                }
            }
        }
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, Some(surface), SERIAL_COUNTER.next_serial());
        }
        Ok(())
    }

    /// Gives the keyboard to the shell, deactivating every managed window.
    pub fn focus_shell(&mut self) {
        let Some(surface) = self
            .shell
            .as_ref()
            .and_then(Window::toplevel)
            .map(|t| t.wl_surface().clone())
        else {
            return;
        };
        for m in &self.windows {
            m.window.set_activated(false);
            if let Some(t) = m.window.toplevel() {
                if t.is_initial_configure_sent() {
                    t.send_pending_configure();
                }
            }
        }
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, Some(surface), SERIAL_COUNTER.next_serial());
        }
    }

    pub fn close_window(&mut self, id: u64) -> Result<(), String> {
        let m = self
            .windows
            .iter()
            .find(|m| m.id == id)
            .ok_or_else(|| format!("no window {id}"))?;
        let toplevel = m
            .window
            .toplevel()
            .ok_or_else(|| format!("window {id} is not an xdg toplevel"))?;
        toplevel.send_close();
        Ok(())
    }

    /// Starts a client on the public socket.
    pub fn spawn(&mut self, command: &[String]) -> Result<u32, String> {
        let (program, args) = command.split_first().ok_or("empty command")?;
        let child = std::process::Command::new(program)
            .args(args)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .env("SMITHAY_TAURI_IPC", &self.ipc_path)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .spawn()
            .map_err(|err| format!("could not start {program}: {err}"))?;
        let pid = child.id();
        self.children.push(child);
        Ok(pid)
    }

    /// Collects exited clients so they do not linger as zombies.
    pub fn reap_children(&mut self) {
        self.children
            .retain_mut(|child| matches!(child.try_wait(), Ok(None)));
    }

    pub fn outputs_info(&self) -> Vec<OutputInfo> {
        self.space
            .outputs()
            .filter_map(|o| {
                let geo = self.space.output_geometry(o)?;
                let refresh_mhz = o.current_mode().map(|m| m.refresh).unwrap_or(0);
                Some(OutputInfo {
                    name: o.name(),
                    x: geo.loc.x,
                    y: geo.loc.y,
                    width: geo.size.w,
                    height: geo.size.h,
                    refresh_mhz,
                })
            })
            .collect()
    }

    pub fn screenshot(&mut self, path: &Path) -> Result<serde_json::Value, String> {
        match &mut self.backend {
            BackendData::Headless(headless) => {
                let (w, h) = headless.screenshot(&self.space, path)?;
                Ok(serde_json::json!({ "width": w, "height": h }))
            }
            BackendData::Winit | BackendData::None => Err("screenshot needs the headless backend".to_owned()),
        }
    }

    /// Answers one IPC command. `subscribe` is the IPC server's.
    pub fn handle_command(&mut self, command: Command) -> Result<serde_json::Value, String> {
        let to_value = |v: Result<serde_json::Value, serde_json::Error>| v.map_err(|e| e.to_string());
        match command {
            Command::Windows => to_value(serde_json::to_value(self.windows_info())),
            Command::Outputs => to_value(serde_json::to_value(self.outputs_info())),
            Command::Focus { window } => self.focus_window(window).map(|()| serde_json::Value::Null),
            Command::Close { window } => self.close_window(window).map(|()| serde_json::Value::Null),
            Command::Spawn { command } => self.spawn(&command).map(|pid| serde_json::json!({ "pid": pid })),
            Command::Screenshot { path } => self.screenshot(&path),
            Command::Status => Ok(serde_json::json!({
                "shell_mapped": self.shell_mapped,
                "windows": self.windows.len(),
                "wayland_display": self.socket_name.to_string_lossy(),
            })),
            Command::Subscribe => Ok(serde_json::Value::Null),
            Command::Quit => {
                self.loop_signal.stop();
                Ok(serde_json::Value::Null)
            }
        }
    }
}
