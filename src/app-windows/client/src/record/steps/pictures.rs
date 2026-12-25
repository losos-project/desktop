//! Steps that save a window's picture, or wait for another one.

use std::path::Path;
use std::time::Duration;

use app_windows_protocol::WindowKind;

use crate::frames::Picture;
use crate::record::arguments::seconds;
use crate::record::world::World;
use crate::record::Run;

impl Run {
    fn save(&mut self, window: u32, name: &str) -> Result<(), String> {
        let seen = self
            .world
            .pictures
            .get(&window)
            .ok_or("no picture of it yet")?;
        let path = self.out.join(format!("{name}.png"));
        save_png(&seen.latest, &path)?;
        self.last_shot = Some(hash(&seen.latest));
        Ok(())
    }

    pub(super) fn shot(&mut self, args: &[&str]) -> Result<(), String> {
        let window = self.current()?.window;
        // The picture after whatever was just sent, not before it.
        self.pump(Duration::from_millis(400), |_| false);
        self.save(window, args.first().ok_or("which name?")?)
    }

    pub(super) fn shot_popup(&mut self, args: &[&str]) -> Result<(), String> {
        let parent = self.current()?;
        let popup = |w: &World| {
            w.windows
                .values()
                .filter(|i| i.app == parent.app && i.kind == WindowKind::Popup)
                .filter(|i| w.pictures.contains_key(&i.window))
                .map(|i| i.window)
                .max()
        };
        if !self.pump(seconds(args.get(1).copied())?, |w| popup(w).is_some()) {
            return Err(format!("no popup of {} came", parent.app));
        }
        let window = popup(&self.world).unwrap();
        self.pump(Duration::from_millis(300), |_| false);
        let info = &self.world.windows[&window];
        eprintln!(
            "          popup {window} {}x{} at ({}, {}) from its window",
            info.width,
            info.height,
            info.x - parent.x,
            info.y - parent.y
        );
        self.save(window, args.first().ok_or("which name?")?)
    }

    pub(super) fn expect_change(&mut self, args: &[&str]) -> Result<(), String> {
        let window = self.current()?.window;
        let before = self.last_shot;
        let changed = self.pump(seconds(args.first().copied())?, |w| {
            w.pictures
                .get(&window)
                .is_some_and(|s| Some(hash(&s.latest)) != before)
        });
        if !changed {
            return Err("the window looks the same as at the last shot".into());
        }
        Ok(())
    }
}

fn hash(picture: &Picture) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (picture.width, picture.height).hash(&mut h);
    picture.pixels.hash(&mut h);
    h.finish()
}

fn save_png(picture: &Picture, path: &Path) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder =
        png::Encoder::new(std::io::BufWriter::new(file), picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    let mut rgb = Vec::with_capacity(picture.width as usize * picture.height as usize * 3);
    for row in picture.pixels.chunks(picture.stride) {
        for px in row[..picture.width as usize * 4].as_chunks::<4>().0 {
            rgb.extend_from_slice(&[px[2], px[1], px[0]]);
        }
    }
    writer.write_image_data(&rgb).map_err(|e| e.to_string())
}
