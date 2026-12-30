//! The PC's sound server for apps, as a socket in here.

use std::{
    fs, io,
    net::Shutdown,
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    thread,
};

use app_windows_machine::Port;
use vsock::{VMADDR_CID_HOST, VsockStream};

/// The way to it.
pub struct Sound;

impl Sound {
    /// The socket, which apps find in `PULSE_SERVER`.
    pub fn socket() -> PathBuf {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
        Path::new(&runtime).join("losos-sound")
    }

    /// Serves it from threads of its own.
    pub fn serve() -> io::Result<()> {
        let socket = Self::socket();
        // One of a server that ended before this one.
        let _ = fs::remove_file(&socket);
        let listener = UnixListener::bind(socket)?;
        thread::spawn(move || {
            for app in listener.incoming().flatten() {
                thread::spawn(move || Self::connect(&app));
            }
        });
        Ok(())
    }

    /// Joins an app to the PC until either hangs up. Without a sound server
    /// there the app is hung up on at once, and goes without.
    fn connect(app: &UnixStream) -> io::Result<()> {
        let pc = VsockStream::connect_with_cid_port(VMADDR_CID_HOST, Port::Sound.number())?;
        let (mut from_pc, mut to_app) = (pc.try_clone()?, app.try_clone()?);
        let back = thread::spawn(move || {
            let _ = io::copy(&mut from_pc, &mut to_app);
            let _ = to_app.shutdown(Shutdown::Both);
        });
        let _ = io::copy(&mut &*app, &mut &pc);
        let _ = pc.shutdown(Shutdown::Both);
        let _ = back.join();
        Ok(())
    }
}
