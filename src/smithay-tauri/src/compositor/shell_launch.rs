//! Starts the shell as the compositor's privileged client.
//!
//! The connection is made here, with a socketpair, and inserted into the
//! display tagged as the shell before the child exists. The child inherits
//! the other end as `WAYLAND_SOCKET`, which libwayland-client (and so GTK)
//! uses instead of connecting by name. Nothing on the public socket can
//! claim to be the shell.

use std::{
    ffi::OsStr,
    os::{fd::AsRawFd, unix::net::UnixStream, unix::process::CommandExt},
    path::Path,
    process::Child,
    sync::Arc,
};

use miette::{IntoDiagnostic, WrapErr};

use super::{
    ShellLaunch,
    state::{ClientRole, ClientState, State},
};

pub fn launch(
    state: &mut State,
    launch: &ShellLaunch,
    public_socket: &OsStr,
    ipc_path: &Path,
) -> miette::Result<Child> {
    let (ours, theirs) = UnixStream::pair()
        .into_diagnostic()
        .wrap_err("creating the shell's socketpair")?;
    state
        .display_handle
        .insert_client(
            ours,
            Arc::new(ClientState {
                role: ClientRole::Shell,
                ..Default::default()
            }),
        )
        .into_diagnostic()
        .wrap_err("inserting the shell's connection")?;

    let fd = theirs.as_raw_fd();
    let mut command = std::process::Command::new(&launch.program);
    command
        .args(&launch.args)
        .env("WAYLAND_SOCKET", fd.to_string())
        .env("WAYLAND_DISPLAY", public_socket)
        .env("SMITHAY_TAURI_IPC", ipc_path)
        .env("GDK_BACKEND", "wayland")
        .env("WEBKIT_DISABLE_DMABUF_RENDERER", "1")
        .env("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
        .env_remove("DISPLAY");
    // SAFETY: the closure runs between fork and exec and calls only fcntl,
    // which is async-signal-safe; it touches no allocator or lock. It clears
    // FD_CLOEXEC so the socket survives exec under the number passed in
    // WAYLAND_SOCKET.
    unsafe {
        command.pre_exec(move || {
            let borrowed = std::os::fd::BorrowedFd::borrow_raw(fd);
            rustix::io::fcntl_setfd(borrowed, rustix::io::FdFlags::empty()).map_err(std::io::Error::from)
        });
    }
    let child = command
        .spawn()
        .into_diagnostic()
        .wrap_err_with(|| format!("starting the shell {}", launch.program.display()))?;
    drop(theirs);
    Ok(child)
}
