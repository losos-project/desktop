//! An offscreen output rendered on the CPU with Pixman. Nothing is drawn
//! until a screenshot asks for it; frame callbacks go out on a 16 ms timer
//! so clients keep committing as they would on a real output.

use std::{path::Path, time::Duration};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, ExportMem, Offscreen, damage::OutputDamageTracker,
            element::surface::WaylandSurfaceRenderElement, pixman::PixmanRenderer,
        },
    },
    desktop::{Space, Window},
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::{
            LoopHandle,
            timer::{TimeoutAction, Timer},
        },
        pixman,
    },
    utils::{Rectangle, Transform},
};

use super::state::{BackendData, State};

const FRAME: Duration = Duration::from_millis(16);

pub struct Headless {
    renderer: PixmanRenderer,
    buffer: pixman::Image<'static, 'static>,
    output: Output,
    size: (i32, i32),
}

pub fn init(state: &mut State, handle: &LoopHandle<'static, State>, size: (i32, i32)) -> miette::Result<()> {
    let mut renderer =
        PixmanRenderer::new().map_err(|err| miette::miette!("creating the Pixman renderer: {err}"))?;
    let buffer = Offscreen::<pixman::Image<'static, 'static>>::create_buffer(
        &mut renderer,
        Fourcc::Argb8888,
        (size.0, size.1).into(),
    )
    .map_err(|err| miette::miette!("allocating the {}x{} offscreen buffer: {err}", size.0, size.1))?;

    let output = Output::new(
        "headless-1".to_owned(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "smithay-tauri".into(),
            model: "headless".into(),
        },
    );
    let mode = Mode {
        size: (size.0, size.1).into(),
        refresh: 60_000,
    };
    let _global = output.create_global::<State>(&state.display_handle);
    output.change_current_state(Some(mode), Some(Transform::Normal), None, Some((0, 0).into()));
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));

    let timer_output = output.clone();
    handle
        .insert_source(Timer::from_duration(FRAME), move |_, _, state| {
            frame(state, &timer_output);
            TimeoutAction::ToDuration(FRAME)
        })
        .map_err(|err| miette::miette!("inserting the frame timer: {err}"))?;

    state.backend = BackendData::Headless(Box::new(Headless {
        renderer,
        buffer,
        output,
        size,
    }));
    Ok(())
}

fn frame(state: &mut State, output: &Output) {
    let elapsed = state.start_time.elapsed();
    state.space.elements().for_each(|window: &Window| {
        window.send_frame(output, elapsed, Some(Duration::ZERO), |_, _| Some(output.clone()));
    });
    state.space.refresh();
    state.popups.cleanup();
    if let Err(err) = state.display_handle.flush_clients() {
        tracing::debug!(%err, "flushing clients failed");
    }
}

impl Headless {
    /// Renders the space and writes it to `path` as a PNG.
    pub fn screenshot(&mut self, space: &Space<Window>, path: &Path) -> Result<(u32, u32), String> {
        let (w, h) = self.size;
        let mut damage = OutputDamageTracker::from_output(&self.output);
        let mut fb = self
            .renderer
            .bind(&mut self.buffer)
            .map_err(|e| format!("bind: {e}"))?;
        smithay::desktop::space::render_output::<_, WaylandSurfaceRenderElement<PixmanRenderer>, _, _>(
            &self.output,
            &mut self.renderer,
            &mut fb,
            1.0,
            0,
            [space],
            &[],
            &mut damage,
            [0.08, 0.08, 0.1, 1.0],
        )
        .map_err(|e| format!("render: {e:?}"))?;
        let mapping = self
            .renderer
            .copy_framebuffer(&fb, Rectangle::from_size((w, h).into()), Fourcc::Argb8888)
            .map_err(|e| format!("copy: {e}"))?;
        let bytes = self
            .renderer
            .map_texture(&mapping)
            .map_err(|e| format!("map: {e}"))?;
        // Argb8888 is little-endian: B, G, R, A in memory.
        let rgba: Vec<u8> = bytes
            .chunks_exact(4)
            .flat_map(|px| [px[2], px[1], px[0], 255])
            .collect();
        let (wu, hu) = (
            u32::try_from(w).map_err(|e| e.to_string())?,
            u32::try_from(h).map_err(|e| e.to_string())?,
        );
        write_png(path, wu, hu, &rgba)?;
        Ok((wu, hu))
    }
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())
}
