//! Windows' side of the app server: what differs from any guest's. The
//! connections, the token and the messages every guest answers the same way
//! are `app-server-core`'s; this is how Windows lists and starts apps,
//! tracks and captures windows, and takes input.

mod dispatch;
mod run;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;

use app_server_core::{Guest, Hub, Locked, Session};
use app_windows_protocol::{self as protocol, AppInfo, Message, Welcome};

use crate::apps::{Apps, Clipboard, Disc, System};
use crate::input::{Input, Windows as Panes};

/// The Windows guest.
pub struct Windows {
    hub: Arc<Hub>,
    apps: Arc<Apps>,
}

impl Guest for Windows {
    type Connection = Input;

    fn describe(&self) -> &'static str {
        "this Windows' app server"
    }

    fn welcome(&self) -> Welcome {
        Welcome {
            version: protocol::VERSION,
            name: System::computer_name(),
            system: System::version(),
            // Windows asks nobody to allow capture or input.
            missing: Vec::new(),
            encoder: "software".to_owned(),
        }
    }

    fn apps(&self) -> Vec<AppInfo> {
        self.apps.installed()
    }

    fn launch(&self, id: &str, file: Option<&Path>) -> Result<(), String> {
        if let Some(file) = file {
            return self.apps.open_with(id, file);
        }
        // A running app comes forward rather than starting a second copy.
        let running = self
            .hub
            .windows
            .locked()
            .values()
            .find(|w| w.info.app == id && w.info.kind.is_window())
            .map(|w| w.info.window)
            // The list is up to two seconds old while nobody watches.
            .filter(|window| Panes::is_open(*window));
        match running {
            Some(window) => Panes::raise(window),
            None => self.apps.launch(id),
        }
    }

    fn connect(&self) -> Input {
        Input::new()
    }

    fn disconnect(&self, input: &mut Input) {
        input.release_all();
    }

    fn input(&self, hub: &Arc<Hub>, session: &Arc<Session>, input: &mut Input, message: Message) {
        Self::control(hub, session, input, message);
    }

    fn clipboard(&self) -> (u64, Option<String>) {
        Clipboard::get()
    }

    fn set_clipboard(&self, text: &str) {
        Clipboard::set(text);
    }

    /// The person's Downloads folder, where browsers put what they fetch.
    fn downloads(&self) -> PathBuf {
        Path::new(&std::env::var_os("USERPROFILE").unwrap_or_else(|| "C:\\Users\\Public".into()))
            .join("Downloads")
    }

    /// Opens a file as a double click in File Explorer would: a document
    /// opens in its program and an installer starts, also one on a disc.
    fn open_file(path: &Path) -> Result<(), String> {
        let Some(disc) = Disc::of(path) else {
            return Self::explore(path);
        };
        // Unpacking can take minutes, and this connection has more to say.
        thread::Builder::new()
            .name("disc".into())
            .spawn(move || {
                if let Err(why) = Self::explore(&disc.target()) {
                    eprintln!("{why}");
                }
            })
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

impl Windows {
    fn explore(path: &Path) -> Result<(), String> {
        // Not through cmd.exe, which reads `&`, `|`, `^` and `%` in a file's
        // name as its own: Explorer is given the path as one argument.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Command::new(Path::new(&root).join("explorer.exe"))
            .arg(path)
            .spawn()
            .map(drop)
            .map_err(|e| format!("Windows could not open {}: {e}", path.display()))
    }
}
