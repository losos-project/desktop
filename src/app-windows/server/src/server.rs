//! macOS's side of the app server: what differs from any guest's. The
//! connections, the token and the messages every guest answers the same way
//! are `app-server-core`'s; this is how macOS lists and starts apps, tracks
//! and captures windows, and takes input.

mod dispatch;
mod run;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use app_server_core::{Guest, Hub, Session};
use app_windows_protocol::{self as protocol, AppInfo, Message, Welcome};
use macos_calls::app_kit::Clipboard;

use crate::{apps, capture, input};
pub use run::main;

struct Mac;

/// What one connection keeps between its messages.
struct Held {
    pointer: input::PointerState,
    keyboard: input::Keyboard,
}

impl Guest for Mac {
    type Connection = Held;

    fn describe(&self) -> &'static str {
        "this Mac's app server"
    }

    fn welcome(&self) -> Welcome {
        Welcome {
            version: protocol::VERSION,
            name: apps::computer_name(),
            system: apps::system_version(),
            missing: input::missing_permissions(),
            encoder: capture::encoder_kind().to_owned(),
        }
    }

    fn apps(&self) -> Vec<AppInfo> {
        apps::installed()
    }

    fn launch(&self, id: &str, file: Option<&Path>) -> Result<(), String> {
        apps::launch(id, file)
    }

    fn connect(&self) -> Held {
        Held {
            pointer: input::PointerState::default(),
            keyboard: input::Keyboard::default(),
        }
    }

    fn disconnect(&self, held: &mut Held) {
        // Keys a host that went away was holding would stay down on the Mac.
        held.keyboard.release_all();
    }

    fn input(&self, hub: &Arc<Hub>, session: &Arc<Session>, held: &mut Held, message: Message) {
        dispatch::input(hub, session, held, message);
    }

    fn clipboard(&self) -> (u64, Option<String>) {
        let (count, text) = Clipboard::read();
        (count.cast_unsigned() as u64, text)
    }

    fn set_clipboard(&self, text: &str) {
        Clipboard::write(text);
    }

    /// The person's Downloads folder, where browsers put what they fetch.
    fn downloads(&self) -> PathBuf {
        Path::new(&std::env::var_os("HOME").unwrap_or_else(|| "/tmp".into())).join("Downloads")
    }

    /// Opens a file as the Finder would: a disk image is mounted and its
    /// window shown, an installer package starts Installer.
    fn open_file(path: &Path) -> Result<(), String> {
        let status = Command::new("/usr/bin/open")
            .arg(path)
            .status()
            .map_err(|e| format!("opening {}: {e}", path.display()))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("macOS could not open {}", path.display()))
        }
    }
}
