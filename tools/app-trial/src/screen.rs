//! The windows on the session's screen, and whether they show anything.

use std::process::Command;

use serde_json::Value;

use crate::{Failure, program::Program};

/// A window, in the screen's pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    pub title: String,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

impl Window {
    /// Every window in Sway's tree but the desktop's own dialogs.
    pub fn all() -> Result<Vec<Self>, Failure> {
        let tree = Program::output(Command::new("swaymsg").args(["-t", "get_tree"]))?;
        let mut windows = Vec::new();
        Self::collect(&serde_json::from_slice(&tree)?, &mut windows);
        Ok(windows)
    }

    fn collect(node: &Value, windows: &mut Vec<Self>) {
        let is_view = node["shell"].is_string() && node["visible"] == true;
        let id = node["app_id"].as_str().unwrap_or_default();
        if is_view && !id.starts_with("xdg-desktop-portal") {
            windows.extend(Self::read(node));
        }
        for list in ["nodes", "floating_nodes"] {
            for child in node[list].as_array().into_iter().flatten() {
                Self::collect(child, windows);
            }
        }
    }

    /// The part of it that is on the screen, which is 1280 by 800.
    fn read(node: &Value) -> Option<Self> {
        let number = |place: &str, name: &str| node[place][name].as_i64();
        let left = number("rect", "x")? + number("window_rect", "x")?;
        let top = number("rect", "y")? + number("window_rect", "y")?;
        let right = left + number("window_rect", "width")?;
        let bottom = top + number("window_rect", "height")?;
        let (x, y) = (left.clamp(0, 1280), top.clamp(0, 800));
        let (width, height) = (right.clamp(0, 1280) - x, bottom.clamp(0, 800) - y);
        (width > 1 && height > 1).then(|| Self {
            title: node["name"].as_str().unwrap_or_default().to_owned(),
            x,
            y,
            width,
            height,
        })
    }

    /// Whether anything is drawn in it.
    pub fn drawn(&self) -> Result<bool, Failure> {
        let place = format!("{},{} {}x{}", self.x, self.y, self.width, self.height);
        let picture = Program::output(Command::new("grim").args(["-t", "ppm", "-g", &place, "-"]))?;
        Ok(Self::has_picture(&picture))
    }

    /// Something other than one colour, on at least one pixel in a thousand.
    /// The picture is a PPM: three numbers of text, then the pixels.
    fn has_picture(ppm: &[u8]) -> bool {
        let header = ppm.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
        let Some((end, _)) = header.take(3).last() else {
            return false;
        };
        let (pixels, _) = ppm[end + 1..].as_chunks::<3>();
        let mut sorted = pixels.to_vec();
        sorted.sort_unstable();
        let most = sorted.chunk_by(PartialEq::eq).map(<[_]>::len).max();
        (pixels.len() - most.unwrap_or(0)) * 1000 >= pixels.len().max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_colour_is_no_picture() {
        let mut ppm = b"P6\n40 25\n255\n".to_vec();
        ppm.extend([7; 3000]);
        assert!(!Window::has_picture(&ppm));
        let end = ppm.len();
        ppm[end - 1] = 9;
        assert!(Window::has_picture(&ppm));
        assert!(!Window::has_picture(b""));
    }

    #[test]
    fn a_window_is_a_view_of_the_app() {
        let view = |id: &str, visible: bool| {
            serde_json::json!({
                "name": "Calculator", "app_id": id, "shell": "xdg_shell", "visible": visible,
                "rect": {"x": 1200, "y": 10}, "window_rect": {"x": 0, "y": 0, "width": 300, "height": 200},
            })
        };
        let tree = serde_json::json!({"nodes": [
            {"nodes": [view("a", false), view("xdg-desktop-portal-gtk", true)]},
            {"floating_nodes": [view("a", true)]},
        ]});
        let mut windows = Vec::new();
        Window::collect(&tree, &mut windows);
        let [window] = windows.as_slice() else {
            panic!("{windows:?}");
        };
        assert_eq!((window.x, window.width), (1200, 80));
    }
}
