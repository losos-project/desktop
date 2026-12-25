//! Opening a window here for one of the guest's: a toplevel, or a popup
//! placed at its offset from its parent.

use app_windows_protocol::{WindowInfo, WindowKind};
use smithay_client_toolkit::{
    reexports::protocols::xdg::shell::client::xdg_positioner::{
        Anchor, ConstraintAdjustment, Gravity,
    },
    shell::{
        xdg::{popup::Popup, window::WindowDecorations, XdgPositioner, XdgSurface},
        WaylandSurface,
    },
};

use super::buffers::Buffers;
use super::shown::{rounded, Role, Shown};
use super::App;
use crate::entries;

impl App {
    pub(super) fn open(&mut self, info: WindowInfo) {
        if self.windows.contains_key(&info.window) {
            return self.changed(info);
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
            .filter(|p| p.configured);
        let role = match (info.kind, parent) {
            (WindowKind::Popup, Some(parent)) => {
                let positioner = match self.positioner(&info, parent) {
                    Ok(p) => p,
                    Err(e) => return eprintln!("app-windows: placing a popup: {e}"),
                };
                let parent_surface = match &parent.role {
                    Role::Toplevel(w) => w.xdg_surface().clone(),
                    Role::Popup(p) => p.xdg_surface().clone(),
                };
                match Popup::from_surface(
                    Some(&parent_surface),
                    &positioner,
                    &qh,
                    surface,
                    &self.xdg,
                ) {
                    Ok(popup) => {
                        popup.wl_surface().commit();
                        Role::Popup(popup)
                    }
                    Err(e) => return eprintln!("app-windows: making a popup: {e}"),
                }
            }
            // A panel with nothing to belong to stands on its own.
            _ => {
                // The guest draws its own title bar.
                let window = self
                    .xdg
                    .create_window(surface, WindowDecorations::RequestClient, &qh);
                window.set_title(info.title.clone());
                window.set_app_id(entries::app_id(&self.options.prefix, &info.app));
                if let Some(Shown {
                    role: Role::Toplevel(parent),
                    ..
                }) = parent
                {
                    window.set_parent(Some(parent));
                }
                window.commit();
                Role::Toplevel(window)
            }
        };
        let size = rounded(info.width, info.height);
        let (size, stretched) = match &role {
            Role::Popup(_) => {
                let (sx, sy) = parent.map(Shown::stretch).unwrap_or((1.0, 1.0));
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
                configured: false,
                size,
                sized_here: stretched,
                asked: None,
                buffers: Buffers::default(),
                last: None,
                resized: false,
                placing: None,
                placed: false,
                drawing: false,
            },
        );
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
        let (w, h) = rounded(info.width * sx, info.height * sy);
        let (_, ox, oy) = parent.fit();
        let x = ((info.x - parent.info.x) * sx + ox).round() as i32;
        let y = ((info.y - parent.info.y) * sy + oy).round() as i32;
        // The anchor has to lie on the parent; whatever of the offset does
        // not is added after.
        let ax = x.clamp(0, parent.size.0 as i32 - 1);
        let ay = y.clamp(0, parent.size.1 as i32 - 1);
        positioner.set_size(w as i32, h as i32);
        positioner.set_anchor_rect(ax, ay, 1, 1);
        positioner.set_anchor(Anchor::TopLeft);
        positioner.set_gravity(Gravity::BottomRight);
        positioner.set_offset(x - ax, y - ay);
        positioner
            .set_constraint_adjustment(ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY);
        Ok(positioner)
    }
}
