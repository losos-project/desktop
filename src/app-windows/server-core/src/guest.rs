//! What differs between guests.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use app_windows_protocol::{AppInfo, Message, Welcome};

use crate::{Hub, Session};

/// What a guest's server does that the core cannot.
pub trait Guest: Send + Sync + 'static {
    /// What one connection keeps between its messages: where its pointer is,
    /// which keys it holds down.
    type Connection: Send;

    /// What this server is, for a host that gets the version wrong: "this
    /// Mac's app server".
    fn describe(&self) -> &'static str;
    /// Its answer to a host that is let in, with what is still missing.
    fn welcome(&self) -> Welcome;
    fn apps(&self) -> Vec<AppInfo>;
    /// Starts an app, to open `file` if there is one.
    ///
    /// # Errors
    ///
    /// Says why it could not.
    fn launch(&self, id: &str, file: Option<&Path>) -> Result<(), String>;
    fn connect(&self) -> Self::Connection;
    /// A host went away; what it held down is let go.
    fn disconnect(&self, connection: &mut Self::Connection);
    /// Input and window management, which only a guest knows how to do:
    /// pointer, button, scroll, key, text, resize, close, focus and menu
    /// messages. Anything else the core has already handled.
    fn input(
        &self,
        hub: &Arc<Hub>,
        session: &Arc<Session>,
        connection: &mut Self::Connection,
        message: Message,
    );
    /// The clipboard's change count and text. The count only has to differ
    /// whenever the clipboard changed.
    fn clipboard(&self) -> (u64, Option<String>);
    fn set_clipboard(&self, text: &str);
    /// Where files a host sends go, and how one is opened once whole.
    fn downloads(&self) -> PathBuf;
    /// Opens a file as the guest's file manager would.
    ///
    /// # Errors
    ///
    /// Says why it could not.
    fn open_file(path: &Path) -> Result<(), String>;
}
