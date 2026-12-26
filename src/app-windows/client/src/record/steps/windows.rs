//! Steps that pick a window, and look at or change its size and title.

use app_windows_protocol::{Message, Resize, WindowKind, WindowRef};

use crate::record::arguments::{number, seconds, trailing_seconds};
use crate::record::world::World;
use crate::record::Run;

impl Run {
    pub(super) fn choose(&mut self, args: &[&str]) -> Result<(), String> {
        let app = args.first().ok_or("which app?")?.to_string();
        let found = |w: &World| {
            w.windows
                .values()
                .filter(|i| i.app == app && i.kind == WindowKind::Normal)
                .filter(|i| w.pictures.contains_key(&i.window))
                // The app's main window, not a palette beside it.
                .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
                .map(|i| i.window)
        };
        if !self.pump(seconds(args.get(1).copied())?, |w| found(w).is_some()) {
            let open: Vec<String> = self
                .world
                .windows
                .values()
                .map(|i| format!("{} \"{}\"", i.app, i.title))
                .collect();
            return Err(format!("no window of {app} with a picture; open: {open:?}"));
        }
        self.current = found(&self.world);
        let info = self.current()?;
        eprintln!(
            "          window {} \"{}\" {}x{} at {}x",
            info.window, info.title, info.width, info.height, info.scale
        );
        Ok(())
    }

    pub(super) fn resize(&self, args: &[&str]) -> Result<(), String> {
        let window = self.current()?.window;
        self.link.send(Message::Resize(Resize {
            window,
            width: number(args.first().copied())?,
            height: number(args.get(1).copied())?,
        }));
        Ok(())
    }

    pub(super) fn expect_size(&mut self, args: &[&str]) -> Result<(), String> {
        let window = self.current()?.window;
        let (width, height) = (
            number(args.first().copied())?,
            number(args.get(1).copied())?,
        );
        // The picture too, not only the window's outline.
        let sized = |w: &World| {
            let close = |a: f64, b: f64| (a - b).abs() <= 2.0;
            w.windows
                .get(&window)
                .zip(w.pictures.get(&window))
                .is_some_and(|(i, s)| {
                    close(i.width, width)
                        && close(i.height, height)
                        && close(f64::from(s.latest.width) / i.scale, width)
                        && close(f64::from(s.latest.height) / i.scale, height)
                })
        };
        if !self.pump(seconds(args.get(2).copied())?, sized) {
            let info = self.current()?;
            return Err(format!("still {}x{}", info.width, info.height));
        }
        Ok(())
    }

    pub(super) fn expect_title(&mut self, rest: &str) -> Result<(), String> {
        let window = self.current()?.window;
        let (title, wait) = trailing_seconds(rest);
        let titled = |w: &World| {
            w.windows
                .get(&window)
                .is_some_and(|i| i.title.contains(&title))
        };
        if !self.pump(wait, titled) {
            return Err(format!("its title is \"{}\"", self.current()?.title));
        }
        Ok(())
    }

    pub(super) fn close(&self) -> Result<(), String> {
        let window = self.current()?.window;
        self.link.send(Message::Close(WindowRef { window }));
        Ok(())
    }

    pub(super) fn expect_closed(&mut self, args: &[&str]) -> Result<(), String> {
        let window = self.current.ok_or("no window")?;
        if !self.pump(seconds(args.first().copied())?, |w| {
            !w.windows.contains_key(&window)
        }) {
            return Err("it is still open".into());
        }
        Ok(())
    }
}
