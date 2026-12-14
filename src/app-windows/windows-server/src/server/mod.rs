//! Windows' side of the app server: what differs from any guest's. The
//! connections, the token and the messages every guest answers the same way
//! are `app-server-core`'s; this is how Windows lists and starts apps,
//! tracks and captures windows, and takes input.

mod dispatch;
mod run;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use app_server_core::{Guest, Hub, Session};
use app_windows_protocol::{self as protocol, AppInfo, Message, Welcome};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::{apps, encode, input};

pub use run::{main, start};

pub(super) struct Windows {
    hub: Arc<Hub>,
}

/// What one connection keeps between its messages.
pub(super) struct Held {
    pub(super) pointer: input::PointerState,
    pub(super) keyboard: input::Keyboard,
}

impl Guest for Windows {
    type Connection = Held;

    fn describe(&self) -> &'static str {
        "this Windows' app server"
    }

    fn welcome(&self) -> Welcome {
        Welcome {
            version: protocol::VERSION,
            name: apps::computer_name(),
            system: apps::system_version(),
            // Windows asks nobody to allow capture or input.
            missing: Vec::new(),
            encoder: encode::Encoder::kind().to_owned(),
        }
    }

    fn apps(&self) -> Vec<AppInfo> {
        apps::installed()
    }

    fn launch(&self, id: &str) -> Result<(), String> {
        // A running app comes forward rather than starting a second copy.
        let running = self
            .hub
            .windows
            .lock()
            .unwrap()
            .values()
            .find(|w| w.info.app == id && w.info.kind == protocol::WindowKind::Normal)
            .map(|w| w.info.window);
        if let Some(window) = running {
            input::raise(window);
            return Ok(());
        }
        apps::launch(id)
    }

    fn connect(&self) -> Held {
        Held {
            pointer: input::PointerState::default(),
            keyboard: input::Keyboard::default(),
        }
    }

    fn disconnect(&self, held: &mut Held) {
        held.keyboard.release_all();
    }

    fn input(&self, hub: &Arc<Hub>, session: &Arc<Session>, held: &mut Held, message: Message) {
        held.dispatch(hub, session, message);
    }

    fn clipboard(&self) -> (u64, Option<String>) {
        apps::clipboard()
    }

    fn set_clipboard(&self, text: &str) {
        apps::set_clipboard(text);
    }

    /// The person's Downloads folder, where browsers put what they fetch.
    fn downloads(&self) -> PathBuf {
        Path::new(&std::env::var_os("USERPROFILE").unwrap_or_else(|| "C:\\Users\\Public".into()))
            .join("Downloads")
    }

    /// Opens a file as a double click in File Explorer would: an installer
    /// starts, a document opens in its program.
    fn open_file(path: &Path) -> Result<(), String> {
        let file: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let open: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(open.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if result.0 as usize > 32 {
            Ok(())
        } else {
            Err(format!("Windows could not open {}", path.display()))
        }
    }
}
