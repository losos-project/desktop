//! Drawing a window's newest picture, when the desktop is ready for one.

use smithay_client_toolkit::{
    compositor::{CompositorHandler, FrameCallbackData},
    reexports::client::{
        protocol::{wl_output, wl_surface::WlSurface},
        Connection, QueueHandle,
    },
};

use super::shown::{offset, pixels, wayland_size, Turn};
use super::App;

impl App {
    pub(super) fn draw(&mut self, window: u32) {
        let Some(shown) = self.windows.get_mut(&window) else {
            // Not a window here, or no longer one: nothing will ask again.
            self.frames.take(window);
            return;
        };
        if shown.turn != Turn::Ready {
            // The picture waits in its mailbox for the frame callback.
            return;
        }
        let picture = match self.frames.take(window) {
            Some(picture) => picture,
            None if shown.resized && shown.last.is_some() => shown.last.take().unwrap(),
            None => return,
        };
        shown.resized = false;
        // With bars beside the picture, the buffer is the surface's shape
        // in the picture's pixels, black but for the picture in its middle.
        let (pw, ph) = (picture.width, picture.height);
        let (scale, ox, oy) = shown.fit();
        let per_point = f64::from(pw) / (shown.info.width.max(1.0) * scale);
        let barred_size = (
            (f64::from(shown.size.0) * per_point).round(),
            (f64::from(shown.size.1) * per_point).round(),
        );
        // A guest's idea of its window's size must not make a buffer of
        // gigabytes: past 64 megapixels the picture is drawn as it is.
        let sane = barred_size.0.is_finite()
            && barred_size.1.is_finite()
            && barred_size.0 * barred_size.1 <= f64::from(1u32 << 26);
        let (bw, bh) = if sane && shown.viewport.is_some() && (ox >= 1.0 || oy >= 1.0) {
            (pixels(barred_size.0).max(pw), pixels(barred_size.1).max(ph))
        } else {
            (pw, ph)
        };
        let barred = (bw, bh) != (pw, ph);
        let stride = if barred {
            bw as usize * 4
        } else {
            picture.stride
        };
        let (Ok(width), Ok(height), Ok(row_bytes)) =
            (i32::try_from(bw), i32::try_from(bh), i32::try_from(stride))
        else {
            return eprintln!("app-windows: a picture of {bw}x{bh} is too large");
        };
        let surface = shown.surface().clone();
        let (pool, memory) = (&mut self.pool, &self.frames.memory);
        let (buffer, canvas) = match shown.buffers.free(pool, memory, width, height, row_bytes) {
            Ok(free) => free,
            Err(e) => return eprintln!("app-windows: no memory for a picture: {e}"),
        };
        if barred {
            canvas.fill(0);
            let row = pw as usize * 4;
            let left = (bw - pw) as usize / 2 * 4;
            let above = (bh - ph) as usize / 2;
            let lines = picture.pixels.chunks(picture.stride).take(ph as usize);
            for (canvas, line) in canvas.chunks_mut(stride).skip(above).zip(lines) {
                canvas[left..left + row].copy_from_slice(&line[..row]);
            }
        } else {
            let n = canvas.len().min(picture.pixels.len());
            canvas[..n].copy_from_slice(&picture.pixels[..n]);
        }

        if buffer.attach_to(&surface).is_err() {
            return;
        }
        surface.damage_buffer(0, 0, width, height);
        match &shown.viewport {
            Some(viewport) => {
                viewport.set_source(0.0, 0.0, f64::from(width), f64::from(height));
                let (width, height) = wayland_size(shown.size);
                viewport.set_destination(width, height);
            }
            // Without a viewport, the nearest whole scale.
            None => surface.set_buffer_scale(offset(shown.info.scale.max(1.0))),
        }
        surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        surface.commit();
        shown.turn = Turn::Drawing;
        shown.last = Some(picture);
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &WlSurface, _: u32) {
        let Some(window) = self.by_surface(surface) else {
            return;
        };
        if let Some(shown) = self.windows.get_mut(&window) {
            if shown.turn == Turn::Drawing {
                shown.turn = Turn::Ready;
            }
        }
        self.draw(window);
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}
