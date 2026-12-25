//! Drawing a window's newest picture, when the desktop is ready for one.

use smithay_client_toolkit::{
    compositor::{CompositorHandler, FrameCallbackData},
    reexports::client::{
        protocol::{wl_output, wl_surface::WlSurface},
        Connection, QueueHandle,
    },
};

use super::App;

impl App {
    pub(super) fn draw(&mut self, window: u32) {
        let Some(shown) = self.windows.get_mut(&window) else {
            // Not a window here, or no longer one: nothing will ask again.
            self.frames.take(window);
            return;
        };
        if !shown.configured || shown.drawing {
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
        let (pw, ph) = (picture.width as usize, picture.height as usize);
        let (scale, ox, oy) = shown.fit();
        let per_point = pw as f64 / (shown.info.width.max(1.0) * scale);
        let barred_size = (
            (f64::from(shown.size.0) * per_point).round(),
            (f64::from(shown.size.1) * per_point).round(),
        );
        // A guest's idea of its window's size must not make a buffer of
        // gigabytes: past 64 megapixels the picture is drawn as it is.
        let sane = barred_size.0.is_finite()
            && barred_size.1.is_finite()
            && barred_size.0 * barred_size.1 <= f64::from(1u32 << 26);
        let (bw, bh, bx, by) = if sane && shown.viewport.is_some() && (ox >= 1.0 || oy >= 1.0) {
            let bw = (barred_size.0 as usize).max(pw);
            let bh = (barred_size.1 as usize).max(ph);
            (bw, bh, (bw - pw) / 2, (bh - ph) / 2)
        } else {
            (pw, ph, 0, 0)
        };
        let barred = (bw, bh) != (pw, ph);
        let (width, height) = (bw as i32, bh as i32);
        let stride = if barred {
            (bw * 4) as i32
        } else {
            picture.stride as i32
        };
        let surface = shown.surface().clone();
        let (pool, memory) = (&mut self.pool, &self.frames.memory);
        let (buffer, canvas) = match shown.buffers.free(pool, memory, width, height, stride) {
            Ok(free) => free,
            Err(e) => return eprintln!("app-windows: no memory for a picture: {e}"),
        };
        if barred {
            canvas.fill(0);
            let row = pw * 4;
            for (y, line) in picture.pixels.chunks(picture.stride).take(ph).enumerate() {
                let at = (by + y) * bw * 4 + bx * 4;
                canvas[at..at + row].copy_from_slice(&line[..row]);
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
                viewport.set_destination(shown.size.0 as i32, shown.size.1 as i32);
            }
            // Without a viewport, the nearest whole scale.
            None => surface.set_buffer_scale(shown.info.scale.round().max(1.0) as i32),
        }
        surface.frame(&self.qh, FrameCallbackData(surface.clone()));
        surface.commit();
        shown.drawing = true;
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
            shown.drawing = false;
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
