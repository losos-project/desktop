//! What the window asks of WebKit, and what reaches WebKit's thread about
//! downloads and extensions.

use super::TabId;
use crate::input::Input;

/// A security key's PIN on its way to the key, which a `Debug` of the
/// command carrying it does not show.
pub struct Pin(pub String);

impl std::fmt::Debug for Pin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pin(..)")
    }
}

/// What the window asks of WebKit.
#[derive(Debug)]
pub enum Command {
    NewTab {
        uri: Option<String>,
        activate: bool,
    },
    Activate(TabId),
    Close(TabId),
    Back(TabId),
    Forward(TabId),
    Reload(TabId),
    Stop(TabId),
    /// Put the tab's address on the desktop's clipboard (through
    /// [`super::Event::Copied`], as a page's own copy goes).
    CopyAddress(TabId),
    /// The page area, in logical pixels, and the window's scale.
    Resize {
        width: i32,
        height: i32,
        scale: f64,
    },
    /// The window gained or lost the keyboard.
    Focus(bool),
    /// The page is on screen or not: a hidden one stops painting, slows
    /// its timers, and pauses its animations and media.
    Shown(bool),
    Input(TabId, Vec<Input>),
    /// Paste `text` into the page: put it on WebKit's clipboard, then
    /// press Ctrl+V there.
    Paste(TabId, String),
    Permission {
        id: u64,
        allow: bool,
        remember: bool,
    },
    /// The PIN the person typed in a security key's bar.
    KeyPin(u64, Pin),
    /// The person pressed Cancel in a security key's bar.
    KeyCancel(u64),
    /// From the thread talking to the keys (danube-webauthn): how it is going,
    /// and the answer for the page once it is over.
    KeyStatus(u64, danube_webauthn::Status),
    KeyDone(u64, String),
    /// For the extension runtime (danube-engine).
    Extensions(ExtCommand),
    /// About a download handed to aria2 (downloads.rs).
    Download(DownloadCommand),
    /// Load `uri` in the tab: a bookmark or a page from the history.
    Load(TabId, String),
    /// Bookmark the tab's page, or take its bookmark away.
    Bookmark(TabId),
    ClearHistory,
    /// derisk's "Find in Page" item: WebKit hands it back to the window
    /// as [`super::Event::ShowFind`], since the find bar is the window's.
    ShowFind,
    /// Highlight `text` in the tab's page and go to the first match; an
    /// empty `text` takes the highlights away.
    Find(TabId, String),
    /// The next match (`true`) or the one before.
    FindAgain(TabId, bool),
    Quit,
}

/// What reaches WebKit's thread about the downloads aria2 fetches.
#[derive(Debug)]
pub enum DownloadCommand {
    /// The cookies for a download arrived: aria2 can start it.
    Start(crate::downloads::Job),
    /// How a download is doing, from aria2's thread.
    Update(crate::downloads::Update),
    /// The person pressed Cancel on its notification.
    Cancel(crate::downloads::DownloadId),
}

/// What the window, derisk's menus or a later `danube install-extension`
/// run ask of the extension runtime.
#[derive(Debug)]
pub enum ExtCommand {
    /// The extension's toolbar button: its popup, or its onClicked.
    Action(String),
    ClosePopup,
    /// Input over the open popup, in its own coordinates.
    PopupInput(Vec<Input>),
    /// Open the extension's options page in a tab.
    Options(String),
    Enable(String, bool),
    /// Load, unload or reload one extension, or all of them (`None`) after
    /// an install.
    Reload(Option<String>),
    /// A manifest `commands` shortcut the window saw.
    Shortcut {
        ext: String,
        command: String,
    },
    /// Carried over from a signal handler that could not borrow the
    /// engine: a load event in an extension view, a view closing itself,
    /// a load event in a tab.
    ViewLoad(u64, u32),
    ViewClosed(u64),
    TabLoad(TabId, u32),
}
