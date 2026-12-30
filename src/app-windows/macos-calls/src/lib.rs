//! Apple's frameworks, as far as macos-app-server needs them and objc2 has no
//! safe call: a module for each. What to do with a window, a picture or a key
//! is macos-app-server's to decide.
//!
//! It is empty on any other system.
#![cfg(target_os = "macos")]

pub mod accessibility;
pub mod app_kit;
mod callback;
pub mod core_graphics;
mod core_media;
mod core_video;
pub mod screen_capture;
pub mod video_toolbox;

pub use core_video::Picture;
