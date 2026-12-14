//! One window's pictures.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use app_server_core::{Hub, Tracked};
use app_windows_protocol::Video;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

use super::Geometry;
use crate::capture::{Capture, Device};
use crate::convert::Crop;
use crate::encode::Encoder;

/// What one window's thread works with.
pub struct Stream<'a> {
    hub: &'a Arc<Hub>,
    id: u32,
    window: HWND,
    tracked: &'a Tracked,
    encoder: Option<Encoder>,
    /// The last picture, for a viewer that needs one while nothing moves.
    last: Option<(Vec<u8>, u32, u32)>,
    sent: bool,
}

impl<'a> Stream<'a> {
    pub fn new(hub: &'a Arc<Hub>, id: u32, tracked: &'a Tracked) -> Self {
        Stream {
            hub,
            id,
            window: Geometry::handle_of(id),
            tracked,
            encoder: None,
            last: None,
            sent: false,
        }
    }

    /// The window's pictures until told to stop or it cannot be captured
    /// any longer.
    pub fn run(mut self, stop: &AtomicBool) -> windows::core::Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        let mut capture = Capture::new(Device::new()?, self.window)?;
        let epoch = Instant::now();
        let mut nv12 = Vec::new();
        while !stop.load(Ordering::Relaxed) {
            let window = self.window;
            let got = capture.next(|content| Some(Self::crop(window, content)), &mut nv12)?;
            let again = self.tracked.keyframe.load(Ordering::Relaxed);
            let (width, height) = match (got, &self.last) {
                (Some((w, h)), _) => {
                    self.last = Some((nv12.clone(), w, h));
                    (w, h)
                }
                // Nothing new on the window, but a viewer that just joined
                // or lost its place needs a picture to start from.
                (None, Some((old, w, h))) if again => {
                    nv12.clone_from(old);
                    (*w, *h)
                }
                _ => {
                    thread::sleep(Duration::from_millis(4));
                    continue;
                }
            };
            self.send(&nv12, width, height, epoch.elapsed().as_micros() as u64)?;
        }
        Ok(())
    }

    /// Pictures of a window have either its whole rectangle, invisible
    /// borders and all, or only what shows.
    fn crop(window: HWND, content: windows::Graphics::SizeInt32) -> Crop {
        let outer = Geometry::rect_of(window);
        let frame = Geometry::frame_of(window);
        let (cw, ch) = (i64::from(content.Width), i64::from(content.Height));
        let whole = (
            i64::from(outer.right - outer.left),
            i64::from(outer.bottom - outer.top),
        ) == (cw, ch);
        if whole {
            Crop {
                x: (frame.left - outer.left).max(0) as usize,
                y: (frame.top - outer.top).max(0) as usize,
                width: (frame.right - frame.left).max(0) as usize,
                height: (frame.bottom - frame.top).max(0) as usize,
            }
        } else {
            Crop {
                x: 0,
                y: 0,
                width: cw.max(0) as usize,
                height: ch.max(0) as usize,
            }
        }
    }

    fn send(
        &mut self,
        picture: &[u8],
        width: u32,
        height: u32,
        micros: u64,
    ) -> windows::core::Result<()> {
        let keyframe = &self.tracked.keyframe;
        if self
            .encoder
            .as_ref()
            .is_none_or(|e| (e.width, e.height) != (width, height))
        {
            self.encoder = Some(Encoder::new(width, height)?);
            keyframe.store(true, Ordering::Relaxed);
        }
        let encoder = self.encoder.as_mut().unwrap();
        if keyframe.swap(false, Ordering::Relaxed) {
            encoder.force_keyframe();
        }
        for out in encoder.encode(picture, micros)? {
            if !self.sent {
                self.sent = true;
                eprintln!(
                    "window {}: first picture sent, {} bytes{}",
                    self.id,
                    out.data.len(),
                    if out.keyframe { ", a keyframe" } else { "" }
                );
            }
            let video = Video {
                window: self.id,
                width,
                height,
                keyframe: out.keyframe,
                micros,
                data: out.data,
            };
            self.hub.video(video, keyframe);
        }
        Ok(())
    }
}
