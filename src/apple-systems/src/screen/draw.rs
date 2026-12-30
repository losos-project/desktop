//! Drawing the newest picture, as large as the window allows, with black
//! beside it.

use smithay_client_toolkit::{
    compositor::{CompositorHandler, FrameCallbackData},
    reexports::client::{
        Connection, QueueHandle,
        protocol::{wl_output, wl_shm::Format, wl_surface::WlSurface},
    },
    shell::{
        WaylandSurface as _,
        xdg::window::{Window, WindowConfigure, WindowHandler},
    },
};

use super::{Screen, Turn};
use crate::panel::Picture;

/// Where the picture is in a canvas of the window's shape, in the
/// picture's own pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fit {
    pub width: usize,
    pub height: usize,
    pub left: usize,
    pub above: usize,
}

impl Fit {
    /// The smallest canvas of the shape of `window` around `picture`.
    pub fn of(picture: (usize, usize), window: (u32, u32)) -> Self {
        let (width, height) = picture;
        let (across, down) = (window.0.max(1) as usize, window.1.max(1) as usize);
        let (wide, tall) = if width * down < height * across {
            ((height * across).div_ceil(down), height)
        } else {
            (width, (width * down).div_ceil(across))
        };
        Self {
            width: wide,
            height: tall,
            left: (wide - width) / 2,
            above: (tall - height) / 2,
        }
    }
}

impl Screen {
    /// Draws the newest picture, if the desktop is ready for one.
    pub(super) fn draw(&mut self) {
        if self.turn != Turn::Window {
            return;
        }
        let newest = self.newest.lock().ok().and_then(|mut newest| newest.take());
        if let Some(picture) = newest {
            self.shown = picture;
            self.redraw();
        }
    }

    /// Draws the last picture again, in the window's size of now.
    pub(super) fn redraw(&mut self) {
        if self.turn == Turn::Unplaced {
            return;
        }
        if let Err(why) = self.put() {
            eprintln!("apple-systems: a picture was not drawn: {why}");
        }
    }

    fn put(&mut self) -> Result<(), String> {
        let blank = Picture {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        };
        let is_blank = !self.is_on || self.shown.pixels.is_empty();
        let picture = if is_blank { &blank } else { &self.shown };
        let fit = Fit::of((picture.width, picture.height), self.size);
        let signed = |number: usize| i32::try_from(number).map_err(|error| error.to_string());
        let (width, height) = (signed(fit.width)?, signed(fit.height)?);
        let (buffer, canvas) = self
            .pool
            .create_buffer(width, height, signed(fit.width * 4)?, Format::Xrgb8888)
            .map_err(|error| error.to_string())?;
        canvas.fill(0);
        let rows = canvas.chunks_exact_mut(fit.width * 4).skip(fit.above);
        for (row, line) in rows.zip(picture.pixels.chunks_exact(picture.width * 4)) {
            row[fit.left * 4..][..line.len()].copy_from_slice(line);
        }
        let surface = self.window.wl_surface();
        buffer
            .attach_to(surface)
            .map_err(|error| error.to_string())?;
        surface.damage_buffer(0, 0, width, height);
        if let Some(viewport) = &self.viewport {
            let side = |side: u32| i32::try_from(side).unwrap_or(i32::MAX).max(1);
            viewport.set_destination(side(self.size.0), side(self.size.1));
        }
        // The desktop says when it wants more.
        surface.frame(&self.desktop, FrameCallbackData(surface.clone()));
        self.window.commit();
        self.turn = Turn::Desktop;
        Ok(())
    }
}

impl WindowHandler for Screen {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.is_over = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Window,
        configure: WindowConfigure,
        _: u32,
    ) {
        if let (Some(width), Some(height)) = configure.new_size {
            self.size = (width.get(), height.get());
        }
        self.turn = Turn::Window;
        self.redraw();
    }
}

impl CompositorHandler for Screen {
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

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {
        self.turn = Turn::Window;
        self.draw();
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

#[cfg(test)]
mod tests {
    use super::Fit;

    #[test]
    fn a_picture_keeps_its_shape() {
        let wide = Fit::of((100, 200), (400, 400));
        assert_eq!(
            (wide.width, wide.height, wide.left, wide.above),
            (200, 200, 50, 0)
        );
        let tall = Fit::of((100, 100), (300, 600));
        assert_eq!(
            (tall.width, tall.height, tall.left, tall.above),
            (100, 200, 0, 50)
        );
        let same = Fit::of((780, 1688), (390, 844));
        assert_eq!((same.width, same.height, same.left), (780, 1688, 0));
    }
}
