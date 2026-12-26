//! Steps that move the pointer, press its buttons and scroll.

use std::thread;
use std::time::Duration;

use app_windows_protocol::{Button, Message, Pointer, Scroll};

use crate::record::arguments::number;
use crate::record::Run;

impl Run {
    pub(super) fn point(&self, verb: &str, args: &[&str]) -> Result<(), String> {
        let window = self.current()?.window;
        let n = |i: usize| number(args.get(i).copied());
        match verb {
            "click" => {
                let (x, y) = (n(0)?, n(1)?);
                let button = match args.get(2).copied() {
                    Some("right") => 1,
                    Some("middle") => 2,
                    _ => 0,
                };
                self.link.send(Message::Pointer(Pointer { window, x, y }));
                for pressed in [true, false] {
                    self.link.send(Message::Button(Button {
                        window,
                        button,
                        pressed,
                        x,
                        y,
                    }));
                }
            }
            "drag" => {
                let (x0, y0, x1, y1) = (n(0)?, n(1)?, n(2)?, n(3)?);
                self.link.send(Message::Pointer(Pointer {
                    window,
                    x: x0,
                    y: y0,
                }));
                self.link.send(Message::Button(Button {
                    window,
                    button: 0,
                    pressed: true,
                    x: x0,
                    y: y0,
                }));
                for i in 1..=20 {
                    let t = f64::from(i) / 20.0;
                    let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
                    self.link.send(Message::Pointer(Pointer { window, x, y }));
                    thread::sleep(Duration::from_millis(16));
                }
                self.link.send(Message::Button(Button {
                    window,
                    button: 0,
                    pressed: false,
                    x: x1,
                    y: y1,
                }));
            }
            _ => {
                let info = self.current()?;
                let (dx, dy) = (n(0)?, n(1)?);
                let (x, y) = (info.width / 2.0, info.height / 2.0);
                self.link.send(Message::Scroll(Scroll {
                    window,
                    x,
                    y,
                    dx,
                    dy,
                }));
            }
        }
        Ok(())
    }
}
