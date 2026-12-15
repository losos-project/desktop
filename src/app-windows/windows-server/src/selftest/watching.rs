//! Watching windows, typing into one, and judging what came back.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use app_windows_protocol::{Message, Text, Video, WindowInfo, WindowKind, WindowRef};

use super::client::Client;
use super::readback::Readback;
use crate::encode::Annex;

/// What one window's stream looked like.
struct Seen {
    pictures: u32,
    keyframes: u32,
    sps: bool,
    idr: bool,
    size: (u32, u32),
    file: File,
}

/// The windows and pictures that came in, and when the typing happened.
pub struct Watching<'a> {
    out: &'a Path,
    windows: BTreeMap<u32, WindowInfo>,
    seen: BTreeMap<u32, Seen>,
    typed: Option<(u32, Instant)>,
    first_picture: Option<Instant>,
    finish: Option<Instant>,
}

impl<'a> Watching<'a> {
    pub fn new(out: &'a Path) -> Self {
        Watching {
            out,
            windows: BTreeMap::new(),
            seen: BTreeMap::new(),
            typed: None,
            first_picture: None,
            finish: None,
        }
    }

    /// Watches until the typing has been seen or 90 seconds have passed.
    pub fn run(mut self, client: &mut Client) -> Result<(), String> {
        let deadline = Instant::now() + Duration::from_secs(90);
        while Instant::now() < deadline && self.finish.is_none_or(|f| Instant::now() < f) {
            match client.next()? {
                Some(Message::WindowOpened(w) | Message::WindowChanged(w)) => self.window(&w),
                Some(Message::WindowClosed(WindowRef { window })) => {
                    self.windows.remove(&window);
                }
                Some(Message::Video(v)) => self.video(&v)?,
                Some(Message::Error(e)) => println!("server error: {}", e.message),
                _ => {}
            }
            self.type_when_ready(client)?;
        }
        self.verdict()
    }

    fn window(&mut self, w: &WindowInfo) {
        if self.windows.insert(w.window, w.clone()).is_none() {
            println!(
                "window {} opened: {:?} \"{}\" {}x{} at {},{} scale {}",
                w.window, w.kind, w.title, w.width, w.height, w.x, w.y, w.scale
            );
        }
    }

    fn video(&mut self, v: &Video) -> Result<(), String> {
        self.first_picture.get_or_insert_with(Instant::now);
        let out = self.out;
        let entry = self.seen.entry(v.window).or_insert_with(|| Seen {
            pictures: 0,
            keyframes: 0,
            sps: false,
            idr: false,
            size: (0, 0),
            file: File::create(out.join(format!("window-{}.h264", v.window))).unwrap(),
        });
        let types = Annex::nal_types(&v.data);
        entry.pictures += 1;
        entry.keyframes += u32::from(v.keyframe);
        entry.sps |= types.contains(&7);
        entry.idr |= types.contains(&5);
        entry.size = (v.width, v.height);
        entry.file.write_all(&v.data).map_err(|e| e.to_string())
    }

    /// Once a window has pictures: focus it, type, watch the typing
    /// arrive, then finish.
    fn type_when_ready(&mut self, client: &mut Client) -> Result<(), String> {
        let ready = self.windows.values().find(|w| {
            w.kind == WindowKind::Normal
                && w.title.contains("Notepad")
                && self.seen.contains_key(&w.window)
        });
        let waited = self
            .first_picture
            .is_some_and(|t| t.elapsed() > Duration::from_secs(3));
        let (Some(w), None, true) = (ready, self.typed, waited) else {
            return Ok(());
        };
        let window = w.window;
        client.send(&Message::Focus(WindowRef { window }))?;
        client.send(&Message::Text(Text {
            window,
            text: "Hello from LosOS".into(),
        }))?;
        self.typed = Some((window, Instant::now()));
        self.finish = Some(Instant::now() + Duration::from_secs(5));
        Ok(())
    }

    fn verdict(&self) -> Result<(), String> {
        for (id, s) in &self.seen {
            println!(
                "window {id}: {} pictures, {} keyframes, {}x{}, sps {}, idr {}",
                s.pictures, s.keyframes, s.size.0, s.size.1, s.sps, s.idr
            );
        }
        let Some((window, _)) = self.typed else {
            return Err("Notepad sent no pictures".into());
        };
        let shown = Readback::of(window)?;
        println!("Notepad shows {shown:?}");
        // Notepad's editor offers no text to read, but its status bar says
        // where the caret is: after the sixteen characters typed.
        if !shown.contains("Hello from LosOS") && !shown.contains("Ln 1, Col 17") {
            return Err("what was typed did not arrive in Notepad".into());
        }
        let good = self
            .seen
            .values()
            .any(|s| s.keyframes >= 1 && s.sps && s.idr && s.pictures >= 5);
        if good {
            Ok(())
        } else {
            Err("no window sent a decodable stream".into())
        }
    }
}
