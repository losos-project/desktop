//! A window inside the current session, for development. Adapted from
//! Smithay's smallvil example.

use std::time::Duration;

use smithay::{
    backend::{
        renderer::{
            damage::OutputDamageTracker, element::surface::WaylandSurfaceRenderElement, gles::GlesRenderer,
        },
        winit::{self, WinitEvent},
    },
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::calloop::LoopHandle,
    utils::{Rectangle, Transform},
};

use super::state::{BackendData, State};

pub fn init(state: &mut State, handle: &LoopHandle<'static, State>) -> miette::Result<()> {
    let (mut backend, winit) =
        winit::init::<GlesRenderer>().map_err(|err| miette::miette!("opening the winit window: {err}"))?;
    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };
    let output = Output::new(
        "winit".to_owned(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "smithay-tauri".into(),
            model: "winit".into(),
        },
    );
    let _global = output.create_global::<State>(&state.display_handle);
    output.change_current_state(Some(mode), Some(Transform::Flipped180), None, Some((0, 0).into()));
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));
    state.backend = BackendData::Winit;

    let mut damage_tracker = OutputDamageTracker::from_output(&output);

    handle
        .insert_source(winit, move |event, _, state| match event {
            WinitEvent::Resized { size, .. } => {
                output.change_current_state(
                    Some(Mode {
                        size,
                        refresh: 60_000,
                    }),
                    None,
                    None,
                    None,
                );
                state.retile();
            }
            WinitEvent::Input(event) => state.process_input_event(event),
            WinitEvent::Redraw => {
                let size = backend.window_size();
                let damage = Rectangle::from_size(size);
                let rendered = match backend.bind() {
                    Ok((renderer, mut framebuffer)) => smithay::desktop::space::render_output::<
                        _,
                        WaylandSurfaceRenderElement<GlesRenderer>,
                        _,
                        _,
                    >(
                        &output,
                        renderer,
                        &mut framebuffer,
                        1.0,
                        0,
                        [&state.space],
                        &[],
                        &mut damage_tracker,
                        [0.08, 0.08, 0.1, 1.0],
                    )
                    .map(|_| ())
                    .map_err(|err| format!("{err:?}")),
                    Err(err) => Err(format!("{err:?}")),
                };
                match rendered {
                    Ok(()) => {
                        if let Err(err) = backend.submit(Some(&[damage])) {
                            tracing::warn!(?err, "submitting a frame failed");
                        }
                    }
                    Err(err) => tracing::warn!(%err, "rendering a frame failed"),
                }
                let elapsed = state.start_time.elapsed();
                state.space.elements().for_each(|window| {
                    window.send_frame(&output, elapsed, Some(Duration::ZERO), |_, _| {
                        Some(output.clone())
                    })
                });
                state.space.refresh();
                state.popups.cleanup();
                let _ = state.display_handle.flush_clients();
                backend.window().request_redraw();
            }
            WinitEvent::CloseRequested => state.loop_signal.stop(),
            _ => {}
        })
        .map_err(|err| miette::miette!("inserting the winit source: {err}"))?;
    Ok(())
}
