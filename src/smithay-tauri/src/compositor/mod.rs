//! The compositor: Smithay state, its Wayland handlers, the backends, the
//! IPC server and the shell launcher.

mod handlers;
mod headless;
mod input;
mod ipc_server;
mod shell_launch;
mod state;
mod winit;

use std::{path::PathBuf, sync::Arc};

use miette::{IntoDiagnostic, WrapErr};
use smithay::reexports::{
    calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic},
    wayland_server::Display,
};
use smithay::wayland::socket::ListeningSocketSource;

pub use state::{ClientRole, ClientState, Managed, State};

/// Where the compositor draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// An offscreen output rendered on the CPU with Pixman; screenshots work.
    Headless,
    /// A window inside the current Wayland or X11 session.
    Winit,
}

/// The program started as the shell, connected through `WAYLAND_SOCKET`.
#[derive(Debug, Clone)]
pub struct ShellLaunch {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// Everything `run` needs.
#[derive(Debug, Clone)]
pub struct Config {
    pub backend: Backend,
    pub size: (i32, i32),
    pub reserve_left: i32,
    pub gap: i32,
    pub shell: Option<ShellLaunch>,
    pub spawn: Vec<Vec<String>>,
    pub ipc_path: Option<PathBuf>,
}

/// Runs the compositor until a `quit` request, the winit window closing, or
/// an error.
pub fn run(config: Config) -> miette::Result<()> {
    let mut event_loop: EventLoop<'static, State> = EventLoop::try_new()
        .into_diagnostic()
        .wrap_err("creating the event loop")?;
    let display: Display<State> = Display::new()
        .into_diagnostic()
        .wrap_err("creating the Wayland display")?;

    let listening = ListeningSocketSource::new_auto()
        .into_diagnostic()
        .wrap_err("binding a wayland-N socket")?;
    let socket_name = listening.socket_name().to_os_string();

    let ipc_path = match &config.ipc_path {
        Some(path) => path.clone(),
        None => {
            let runtime = std::env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .ok_or_else(|| miette::miette!("XDG_RUNTIME_DIR is not set and --ipc was not given"))?;
            crate::ipc::socket_path(&runtime, &socket_name.to_string_lossy())
        }
    };

    let mut state = State::new(
        &display,
        &event_loop,
        socket_name.clone(),
        ipc_path.clone(),
        &config,
    );

    let handle = event_loop.handle();
    handle
        .insert_source(listening, |stream, _, state| {
            if let Err(err) = state
                .display_handle
                .insert_client(stream, Arc::new(ClientState::default()))
            {
                tracing::warn!(%err, "could not accept a Wayland client");
            }
        })
        .map_err(|err| miette::miette!("inserting the Wayland socket into the loop: {err}"))?;
    handle
        .insert_source(
            Generic::new(display, Interest::READ, Mode::Level),
            |_, display, state| {
                // SAFETY: the display is owned by this source and never dropped
                // while the loop dispatches it.
                let display = unsafe { display.get_mut() };
                if let Err(err) = display.dispatch_clients(state) {
                    tracing::warn!(%err, "dispatching Wayland clients failed");
                }
                Ok(PostAction::Continue)
            },
        )
        .map_err(|err| miette::miette!("inserting the display into the loop: {err}"))?;

    match config.backend {
        Backend::Headless => headless::init(&mut state, &handle, config.size)?,
        Backend::Winit => winit::init(&mut state, &handle)?,
    }

    ipc_server::start(&ipc_path, &handle)?;
    tracing::info!(socket = %socket_name.to_string_lossy(), ipc = %ipc_path.display(), "compositor is listening");

    let mut shell_child = match &config.shell {
        Some(launch) => {
            let child = shell_launch::launch(&mut state, launch, &socket_name, &ipc_path)?;
            tracing::info!(pid = child.id(), "shell started");
            Some(child)
        }
        None => None,
    };

    for command in &config.spawn {
        match state.spawn(command) {
            Ok(pid) => tracing::info!(pid, ?command, "spawned client"),
            Err(err) => tracing::warn!(%err, ?command, "could not spawn client"),
        }
    }

    let result = event_loop
        .run(None, &mut state, |state| {
            state.reap_children();
            state.publish_changes();
        })
        .into_diagnostic()
        .wrap_err("running the event loop");

    if let Some(child) = shell_child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = std::fs::remove_file(&ipc_path);
    result
}
