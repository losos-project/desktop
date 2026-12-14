//! One window's pictures, from Windows.Graphics.Capture: the window alone,
//! whatever covers it on the guest's screen, without its cursor. Windows
//! draws with the GPU where there is one and with WARP, its software
//! rasterizer, where there is not, which is what a QEMU guest has.
//!
//! `windows-capture` runs the capture on a thread of its own and calls
//! [`Grab`] for each new picture, which keeps the newest for the stream
//! thread to take.

mod latest;

use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use std::sync::Arc;

pub use latest::{Latest, Waited};

/// The handler `windows-capture` calls for each picture.
pub struct Grab {
    latest: Arc<Latest>,
    scratch: Vec<u8>,
}

impl GraphicsCaptureApiHandler for Grab {
    type Flags = Arc<Latest>;
    type Error = String;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Grab {
            latest: ctx.flags,
            scratch: Vec::new(),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        let (width, height) = (frame.width(), frame.height());
        let buffer = frame.buffer().map_err(|e| e.to_string())?;
        self.latest
            .put(buffer.as_nopadding_buffer(&mut self.scratch), width, height);
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        self.latest.close();
        Ok(())
    }
}

impl Grab {
    /// Starts capturing a window into `latest`.
    ///
    /// # Errors
    ///
    /// When Windows cannot capture the window.
    pub fn start(
        window: u32,
        latest: &Arc<Latest>,
    ) -> Result<windows_capture::capture::CaptureControl<Grab, String>, String> {
        let handle = usize::try_from(window).map_err(|e| e.to_string())?;
        let settings = Settings::new(
            Window::from_raw_hwnd(handle as *mut _),
            CursorCaptureSettings::WithoutCursor,
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Default,
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            latest.clone(),
        );
        Grab::start_free_threaded(settings).map_err(|e| e.to_string())
    }
}
