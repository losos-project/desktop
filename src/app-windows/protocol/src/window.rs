//! The guest's windows: what the host knows of each, and its pictures.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowKind {
    /// A window of its own.
    Normal,
    /// A menu, tooltip or panel that belongs over [`WindowInfo::parent`],
    /// at its offset from it.
    Popup,
    /// A window of its own that covers the guest's whole screen, as a game or
    /// a film does.
    Fullscreen,
}

impl WindowKind {
    /// Whether it is a window of its own, rather than part of another.
    #[must_use]
    pub const fn is_window(self) -> bool {
        matches!(self, Self::Normal | Self::Fullscreen)
    }
}

/// A window as the host sees it: where it is on the guest's screen and how
/// big, in the guest's logical units (points on macOS), and how many video
/// pixels each unit is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub window: u32,
    /// The [`AppInfo::id`](crate::AppInfo::id) of the app it belongs to.
    pub app: String,
    pub title: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    pub kind: WindowKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRef {
    pub window: u32,
}

/// A picture of one window: H.264 in Annex B, `width` by `height` pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub window: u32,
    pub width: u32,
    pub height: u32,
    pub keyframe: bool,
    pub micros: u64,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resize {
    pub window: u32,
    pub width: f64,
    pub height: f64,
}
