//! What WebKit tells the window, and the extensions as it lists them.

use super::{KeyAsk, PermissionAsk, Tab, TabId};
use crate::frame::Frame;

/// An installed extension as the menus and the palette list it.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// The toolbar button's title, with its badge when it has one.
    pub title: String,
    /// It has an options page.
    pub options: bool,
    pub commands: Vec<Shortcut>,
}

/// A keyboard shortcut from an extension's manifest.
#[derive(Clone, Debug, PartialEq)]
pub struct Shortcut {
    pub name: String,
    /// As the manifest writes it (`Ctrl+Shift+L`), when it has one.
    pub key: Option<String>,
}

/// What WebKit tells the window.
#[derive(Debug)]
pub enum Event {
    /// A tab joined the end of the strip.
    Opened(Tab),
    /// A tab's title, address, progress or history changed; `crashed` is
    /// not carried, the window keeps it from [`Event::Crashed`].
    Changed(Tab),
    /// A load began, so a page that had crashed is running again.
    LoadStarted(TabId),
    Crashed(TabId),
    /// A load failed for good (not cancelled by the next one): the
    /// address and why. WebKit shows its error page in the tab.
    LoadFailed {
        tab: TabId,
        uri: String,
        error: String,
    },
    Activated(TabId),
    Closed(TabId),
    /// A tab's latest frame, at device pixels.
    Frame(TabId, Frame),
    /// Where the pointer's link goes, for the status line.
    HoveredLink(Option<String>),
    /// Text a page put on the clipboard, for the window to hand to the
    /// desktop's.
    Copied(String),
    /// A one-line message for the person: a finished download when
    /// nothing shows notifications, an extension's notification.
    Notice(String),
    Permission(PermissionAsk),
    /// The request was answered (or its tab closed); the bar goes away.
    PermissionDone(u64),
    /// A site asks for a security key, and how that goes until it is over.
    Key(KeyAsk),
    KeyStatus(u64, danube_webauthn::Status),
    KeyDone(u64),
    /// How many content blocker rule sets are in force, for the Page menu.
    Filters(usize),
    /// The installed extensions, whenever they or their badges change.
    Extensions(Vec<ExtensionInfo>),
    /// An extension's popup opened, `width` by `height` logical pixels,
    /// to be drawn over the page's top right corner.
    PopupOpened {
        ext: String,
        width: i32,
        height: i32,
    },
    PopupFrame(Frame),
    PopupClosed,
    /// Open the find bar.
    ShowFind,
    /// How many matches the tab's search found, `None` for none.
    Found(TabId, Option<u32>),
    /// The history, newest first, and the bookmarks, whenever either
    /// changes; the history only as far as the menu lists it.
    Library {
        history: Vec<crate::library::Page>,
        bookmarks: Vec<crate::library::Page>,
    },
    /// WebKit is gone; the window closes.
    Quit,
}
