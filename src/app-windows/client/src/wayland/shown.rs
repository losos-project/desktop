//! A guest window as it is shown here, and where its picture goes in it.

use app_windows_protocol::{WindowInfo, WindowKind};
use num_traits::ToPrimitive;
use smithay_client_toolkit::{
    reexports::{
        client::protocol::wl_surface::WlSurface,
        protocols::wp::viewporter::client::wp_viewport::WpViewport,
    },
    shell::{
        xdg::{popup::Popup, window::Window},
        WaylandSurface,
    },
};

use super::buffers::Buffers;
use crate::frames::Picture;

pub(super) enum Role {
    Toplevel(Window),
    Popup(Popup),
}

/// Whether a window may be drawn, which the compositor decides.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
    /// The compositor has not configured the window yet.
    Unconfigured,
    /// The next picture is drawn as soon as it comes.
    Ready,
    /// A picture is on screen, and the compositor has not yet said when to
    /// draw the next.
    Drawing,
}

pub(super) struct Shown {
    pub(super) info: WindowInfo,
    pub(super) role: Role,
    pub(super) viewport: Option<WpViewport>,
    pub(super) turn: Turn,
    /// Its size here, in logical pixels: the guest's own unless the desktop
    /// gave it another.
    pub(super) size: (u32, u32),
    /// Whether the desktop chose the size (tiled, maximized, full screen),
    /// so the guest's own changes do not undo it.
    pub(super) sized_here: bool,
    /// The last size asked of the guest, so it is asked once.
    pub(super) asked: Option<(u32, u32)>,
    pub(super) buffers: Buffers,
    /// The picture on screen, drawn again when the desktop resizes the
    /// window and the guest sends no new one, as a window that will not
    /// take the size never does.
    pub(super) last: Option<Picture>,
    /// The size changed since the last picture was drawn.
    pub(super) resized: bool,
    /// Its first tile, while it floats and the guest is resized to it.
    pub(super) placing: Option<(u32, u32)>,
    /// Its first size here came, so it is placed only once.
    pub(super) placed: bool,
}

impl Shown {
    pub(super) fn surface(&self) -> &WlSurface {
        match &self.role {
            Role::Toplevel(w) => w.wl_surface(),
            Role::Popup(p) => p.wl_surface(),
        }
    }

    /// Guest points for a position on this surface, kept on the guest's
    /// window so a press on the bars beside it lands on its edge and not on
    /// whatever is behind it on the guest.
    pub(super) fn to_guest(&self, x: f64, y: f64) -> (f64, f64) {
        let (scale, ox, oy) = self.fit();
        (
            ((x - ox) / scale).clamp(0.0, self.info.width),
            ((y - oy) / scale).clamp(0.0, self.info.height),
        )
    }

    /// How many logical pixels here one guest point takes, across and down.
    pub(super) fn stretch(&self) -> (f64, f64) {
        let (scale, _, _) = self.fit();
        (scale, scale)
    }

    /// Where the guest's picture goes on this surface: how many logical
    /// pixels a guest point takes, and its offset from the top left. A size
    /// the desktop chose that the guest's window does not take, as a
    /// dialog or Calculator never does, keeps the picture's shape and
    /// centres it, with bars around it, instead of stretching it. It is
    /// made smaller to fit a smaller size but never larger than the guest
    /// draws it: a dialog blown up to half the screen is blurred, and its
    /// text no longer matches the desktop's.
    pub(super) fn fit(&self) -> (f64, f64, f64) {
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        let (gw, gh) = (self.info.width.max(1.0), self.info.height.max(1.0));
        // What covers the guest's screen covers this one, whichever is larger.
        let most = match self.info.kind {
            WindowKind::Fullscreen => f64::INFINITY,
            WindowKind::Normal | WindowKind::Popup => 1.0,
        };
        let scale = (w / gw).min(h / gh).clamp(f64::MIN_POSITIVE, most);
        (scale, (w - gw * scale) / 2.0, (h - gh * scale) / 2.0)
    }
}

pub(super) fn rounded(width: f64, height: f64) -> (u32, u32) {
    (pixels(width.max(1.0)), pixels(height.max(1.0)))
}

/// `length` in whole pixels; none for one below nothing, or no number.
pub(super) fn pixels(length: f64) -> u32 {
    let most = f64::from(u32::MAX);
    length.round().clamp(0.0, most).to_u32().unwrap_or(0)
}

/// `length` in whole pixels, which may lie to the left or above.
pub(super) fn offset(length: f64) -> i32 {
    let (least, most) = (f64::from(i32::MIN), f64::from(i32::MAX));
    length.round().clamp(least, most).to_i32().unwrap_or(0)
}

/// A size as Wayland's requests take it, which refuse one below nothing.
pub(super) fn wayland_size((width, height): (u32, u32)) -> (i32, i32) {
    let signed = |length: u32| i32::try_from(length).unwrap_or(i32::MAX);
    (signed(width), signed(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_become_whole_pixels() {
        assert_eq!(rounded(0.2, 99.5), (1, 100));
        assert_eq!((pixels(-3.0), pixels(f64::NAN)), (0, 0));
        assert_eq!(pixels(1.0e300), u32::MAX);
        assert_eq!((offset(-2.5), offset(2.4)), (-3, 2));
        assert_eq!((offset(-1.0e300), offset(f64::NAN)), (i32::MIN, 0));
        assert_eq!(wayland_size((640, u32::MAX)), (640, i32::MAX));
    }
}
