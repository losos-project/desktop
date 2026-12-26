//! The pointer, from the desktop to the guest window under it.

use app_windows_protocol::{Button, Message, Pointer, Scroll};
use smithay_client_toolkit::{
    reexports::client::{protocol::wl_pointer::WlPointer, Connection, QueueHandle},
    seat::pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler},
};

use super::App;

/// Linux's mouse button codes, which Wayland passes on.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

/// A left press on a window, kept so that the guest moving that window
/// while it is held, which is its title bar being dragged, moves the window
/// here instead.
#[derive(Clone, Copy)]
pub(super) struct Press {
    pub(super) window: u32,
    pub(super) serial: u32,
    pub(super) x: f64,
    pub(super) y: f64,
}

impl App {
    fn send_pointer(&self, window: u32, x: f64, y: f64) {
        if let Some(shown) = self.windows.get(&window) {
            let (x, y) = shown.to_guest(x, y);
            self.link.send(Message::Pointer(Pointer { window, x, y }));
        }
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let Some(window) = self.by_surface(&event.surface) else {
                continue;
            };
            let (x, y) = event.position;
            match event.kind {
                PointerEventKind::Enter { .. } => {
                    self.under_pointer = Some(window);
                    if let Some(pointer) = &self.pointer {
                        let _ = pointer.set_cursor(conn, CursorIcon::Default);
                    }
                    self.send_pointer(window, x, y);
                }
                PointerEventKind::Leave { .. } => self.under_pointer = None,
                PointerEventKind::Motion { .. } => self.send_pointer(window, x, y),
                PointerEventKind::Press { button, serial, .. }
                | PointerEventKind::Release { button, serial, .. } => {
                    let pressed = matches!(event.kind, PointerEventKind::Press { .. });
                    let button = match button {
                        BTN_LEFT => 0,
                        BTN_RIGHT => 1,
                        BTN_MIDDLE => 2,
                        _ => continue,
                    };
                    let Some(shown) = self.windows.get(&window) else {
                        continue;
                    };
                    let (gx, gy) = shown.to_guest(x, y);
                    if button == 0 {
                        if pressed {
                            self.press = Some(Press {
                                window,
                                serial,
                                x: gx,
                                y: gy,
                            });
                            self.swallow_release = false;
                        } else {
                            self.press = None;
                            if std::mem::take(&mut self.swallow_release) {
                                continue;
                            }
                        }
                    }
                    self.link.send(Message::Button(Button {
                        window,
                        button,
                        pressed,
                        x: gx,
                        y: gy,
                    }));
                }
                PointerEventKind::Axis {
                    horizontal,
                    vertical,
                    ..
                } => {
                    let Some(shown) = self.windows.get(&window) else {
                        continue;
                    };
                    let (gx, gy) = shown.to_guest(x, y);
                    // A wheel's notch is 15 pixels where only steps are
                    // given.
                    let amount = |a: &smithay_client_toolkit::seat::pointer::AxisScroll| {
                        if a.absolute == 0.0 {
                            f64::from(a.discrete) * 15.0
                        } else {
                            a.absolute
                        }
                    };
                    let (dx, dy) = (amount(&horizontal), amount(&vertical));
                    if dx != 0.0 || dy != 0.0 {
                        self.link.send(Message::Scroll(Scroll {
                            window,
                            x: gx,
                            y: gy,
                            dx,
                            dy,
                        }));
                    }
                }
            }
        }
    }
}
