//! Smithay's protocol handlers. Adapted from Smithay's smallvil example;
//! move and resize requests are ignored because windows are tiled.

use smithay::{
    backend::renderer::utils::{on_commit_buffer_handler, with_renderer_surface_state},
    delegate_compositor, delegate_data_device, delegate_output, delegate_seat, delegate_shm,
    delegate_xdg_shell,
    desktop::{PopupKind, Window, find_popup_root_surface, get_popup_toplevel_coords},
    input::{Seat, SeatHandler, SeatState, pointer::CursorImageStatus},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::{
            Client, Resource,
            protocol::{wl_buffer, wl_seat, wl_surface::WlSurface},
        },
    },
    utils::Serial,
    wayland::{
        buffer::BufferHandler,
        compositor::{
            CompositorClientState, CompositorHandler, CompositorState, get_parent, is_sync_subsurface,
        },
        output::OutputHandler,
        selection::{
            SelectionHandler,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
                set_data_device_focus,
            },
        },
        shell::xdg::{PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState},
        shm::{ShmHandler, ShmState},
    },
};

use super::state::{ClientRole, ClientState, Managed, State};
use crate::ipc::Event;

static FALLBACK_CLIENT_STATE: std::sync::LazyLock<CompositorClientState> =
    std::sync::LazyLock::new(CompositorClientState::default);

impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        match client.get_data::<ClientState>() {
            Some(data) => &data.compositor_state,
            None => &FALLBACK_CLIENT_STATE,
        }
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            if let Some(window) = self
                .space
                .elements()
                .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == &root))
            {
                window.on_commit();
            }
        }

        // The initial configure goes out on the first commit, carrying the
        // size and states set when the toplevel was created.
        if let Some(toplevel) = self
            .space
            .elements()
            .filter_map(Window::toplevel)
            .find(|t| t.wl_surface() == surface)
        {
            if !toplevel.is_initial_configure_sent() {
                toplevel.send_configure();
            }
        }

        self.popups.commit(surface);
        if let Some(PopupKind::Xdg(xdg)) = self.popups.find_popup(surface) {
            if !xdg.is_initial_configure_sent() {
                if let Err(err) = xdg.send_configure() {
                    tracing::warn!(?err, "initial popup configure failed");
                }
            }
        }

        if !self.shell_mapped && self.is_shell_surface(surface) {
            let has_buffer = with_renderer_surface_state(surface, |s| s.buffer().is_some()).unwrap_or(false);
            if has_buffer {
                self.shell_mapped = true;
                tracing::info!("shell surface mapped");
                self.emit(Event::ShellMapped {});
            }
        }

        if self.managed_by_surface(surface).is_some() {
            self.changes_pending = true;
        }
    }
}

impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for State {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<State> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, _image: CursorImageStatus) {}

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let dh = &self.display_handle;
        let client = focused.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client);
        let id = focused.and_then(|s| self.managed_by_surface(s));
        self.emit(Event::FocusChanged { id });
        // The keyboard's lock is held during this callback, and window_info
        // reads the keyboard focus: publish later, from the loop.
        self.changes_pending = true;
    }
}

impl SelectionHandler for State {
    type SelectionUserData = ();
}

impl DataDeviceHandler for State {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for State {}
impl ServerDndGrabHandler for State {}
impl OutputHandler for State {}

impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let role = surface
            .wl_surface()
            .client()
            .and_then(|c| c.get_data::<ClientState>().map(|d| d.role))
            .unwrap_or_default();
        let window = Window::new_wayland_window(surface.clone());
        match role {
            ClientRole::Shell if self.shell.is_none() => {
                surface.with_pending_state(|s| {
                    s.states.set(xdg_toplevel::State::Fullscreen);
                });
                self.shell = Some(window);
                tracing::info!("shell toplevel created");
                self.retile();
                self.focus_shell();
            }
            ClientRole::Shell | ClientRole::Normal => {
                let id = self.allocate_id();
                self.windows.push(Managed {
                    id,
                    window,
                    last: None,
                });
                self.retile();
                if let Err(err) = self.focus_window(id) {
                    tracing::warn!(%err, "could not focus a new window");
                }
                if let Some(m) = self.windows.iter().find(|m| m.id == id) {
                    let info = self.window_info(m);
                    tracing::info!(id, app_id = ?info.app_id, "window opened");
                    self.emit(Event::WindowOpened { window: info });
                }
            }
        }
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        if self.is_shell_surface(surface.wl_surface()) {
            if let Some(shell) = self.shell.take() {
                self.space.unmap_elem(&shell);
            }
            self.shell_mapped = false;
            tracing::warn!("shell toplevel destroyed");
            return;
        }
        let Some(index) = self.windows.iter().position(|m| {
            m.window
                .toplevel()
                .is_some_and(|t| t.wl_surface() == surface.wl_surface())
        }) else {
            return;
        };
        let removed = self.windows.remove(index);
        self.space.unmap_elem(&removed.window);
        tracing::info!(id = removed.id, "window closed");
        self.emit(Event::WindowClosed { id: removed.id });
        self.retile();
        match self.windows.last().map(|m| m.id) {
            Some(next) => {
                if let Err(err) = self.focus_window(next) {
                    tracing::warn!(%err, "could not move focus");
                }
            }
            None => self.focus_shell(),
        }
    }

    fn title_changed(&mut self, _surface: ToplevelSurface) {
        self.changes_pending = true;
    }

    fn app_id_changed(&mut self, _surface: ToplevelSurface) {
        self.changes_pending = true;
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.unconstrain_popup(&surface);
        if let Err(err) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            tracing::warn!(?err, "could not track a popup");
        }
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {}
}

impl State {
    fn unconstrain_popup(&self, popup: &PopupSurface) {
        let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else {
            return;
        };
        let Some(window) = self
            .space
            .elements()
            .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == &root))
        else {
            return;
        };
        let Some(output) = self.space.outputs().next() else {
            return;
        };
        let (Some(output_geo), Some(window_geo)) = (
            self.space.output_geometry(output),
            self.space.element_geometry(window),
        ) else {
            return;
        };
        let mut target = output_geo;
        target.loc -= get_popup_toplevel_coords(&PopupKind::Xdg(popup.clone()));
        target.loc -= window_geo.loc;
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(target);
        });
    }
}

delegate_compositor!(State);
delegate_shm!(State);
delegate_seat!(State);
delegate_data_device!(State);
delegate_output!(State);
delegate_xdg_shell!(State);
