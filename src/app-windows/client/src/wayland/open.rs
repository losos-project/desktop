//! Opening a window here for one of the guest's: a toplevel, or a popup
//! placed at its offset from its parent.

use app_windows_protocol::{WindowInfo, WindowKind};
use smithay_client_toolkit::{
    reexports::{
        client::protocol::wl_surface::WlSurface,
        protocols::xdg::shell::client::xdg_positioner::{Anchor, ConstraintAdjustment, Gravity},
    },
    shell::{
        xdg::{popup::Popup, window::WindowDecorations, XdgPositioner, XdgSurface},
        WaylandSurface,
    },
};

use super::buffers::Buffers;
use super::shown::{offset, rounded, wayland_size, Role, Shown, Turn};
use super::App;
use crate::entries;

impl App {
    pub(super) fn open(&mut self, info: WindowInfo) {
        if self.windows.contains_key(&info.window) {
            return self.changed(&info);
        }
        let qh = self.qh.clone();
        let surface = self.compositor.create_surface(&qh);
        let viewport = self
            .viewporter
            .get()
            .ok()
            .map(|v| v.get_viewport(&surface, &qh, ()));
        let parent = info
            .parent
            .and_then(|p| self.windows.get(&p))
            .filter(|p| p.turn != Turn::Unconfigured);
        let opened = match (info.kind, parent) {
            (WindowKind::Popup, Some(parent)) => self.popup(&info, parent, surface),
            // A panel with nothing to belong to stands on its own.
            _ => Ok(self.toplevel(&info, parent, surface)),
        };
        let role = match opened {
            Ok(role) => role,
            Err(e) => return eprintln!("app-windows: {e}"),
        };
        let size = rounded(info.width, info.height);
        let (size, stretched) = match &role {
            Role::Popup(_) => {
                let (sx, sy) = parent.map_or((1.0, 1.0), Shown::stretch);
                (rounded(info.width * sx, info.height * sy), true)
            }
            Role::Toplevel(_) => (size, false),
        };
        self.windows.insert(
            info.window,
            Shown {
                info,
                role,
                viewport,
                turn: Turn::Unconfigured,
                size,
                sized_here: stretched,
                asked: None,
                buffers: Buffers::default(),
                last: None,
                resized: false,
                placing: None,
                placed: false,
            },
        );
    }

    /// A popup of `parent`, placed where the guest has it.
    fn popup(&self, info: &WindowInfo, parent: &Shown, surface: WlSurface) -> Result<Role, String> {
        let positioner = self
            .positioner(info, parent)
            .map_err(|e| format!("placing a popup: {e}"))?;
        let parent = match &parent.role {
            Role::Toplevel(w) => w.xdg_surface(),
            Role::Popup(p) => p.xdg_surface(),
        };
        let popup = Popup::from_surface(Some(parent), &positioner, &self.qh, surface, &self.xdg)
            .map_err(|e| format!("making a popup: {e}"))?;
        popup.wl_surface().commit();
        Ok(Role::Popup(popup))
    }

    /// A window of its own, over `parent` if that is one too.
    fn toplevel(&self, info: &WindowInfo, parent: Option<&Shown>, surface: WlSurface) -> Role {
        // The guest draws its own title bar.
        let window = self
            .xdg
            .create_window(surface, WindowDecorations::RequestClient, &self.qh);
        window.set_title(info.title.clone());
        window.set_app_id(entries::app_id(&self.options.prefix, &info.app));
        if info.kind == WindowKind::Fullscreen {
            window.set_fullscreen(None);
        }
        if let Some(Role::Toplevel(parent)) = parent.map(|p| &p.role) {
            window.set_parent(Some(parent));
        }
        window.commit();
        Role::Toplevel(window)
    }

    /// Where a popup goes: at its offset from its parent, in the parent's
    /// pixels here, and slid back onto the screen if that is off it.
    pub(super) fn positioner(
        &self,
        info: &WindowInfo,
        parent: &Shown,
    ) -> Result<XdgPositioner, String> {
        let positioner = XdgPositioner::new(&self.xdg).map_err(|e| e.to_string())?;
        let (sx, sy) = parent.stretch();
        let (w, h) = wayland_size(rounded(info.width * sx, info.height * sy));
        let (_, ox, oy) = parent.fit();
        let x = offset((info.x - parent.info.x) * sx + ox);
        let y = offset((info.y - parent.info.y) * sy + oy);
        // The anchor has to lie on the parent; whatever of the offset does
        // not is added after.
        let (width, height) = wayland_size(parent.size);
        let ax = x.clamp(0, width - 1);
        let ay = y.clamp(0, height - 1);
        positioner.set_size(w, h);
        positioner.set_anchor_rect(ax, ay, 1, 1);
        positioner.set_anchor(Anchor::TopLeft);
        positioner.set_gravity(Gravity::BottomRight);
        positioner.set_offset(x - ax, y - ay);
        positioner
            .set_constraint_adjustment(ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY);
        Ok(positioner)
    }
}
