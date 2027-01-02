//! WebKit's and WPE's objects as Rust types that own them: each holds one
//! reference, takes another when cloned and gives it back when dropped,
//! and offers the calls Danube makes as methods on `&self`. Signals take
//! closures, which `GObject` frees with the connection, and hand them the
//! emitting object borrowed. The `unsafe` of ffi.rs ends here: the engine
//! never sees a pointer.
//!
//! Every object belongs to the thread that made it, which is the GLib main
//! loop's; none of these types is `Send`, so the compiler keeps it there.
//! What makes the first of them panics on any other thread (thread.rs).

use crate::ffi::gboolean;

pub mod ffi;

mod cstrings;
mod finish;
mod folders;
mod object;
mod thread;

// GLib's main loop and its sources.
mod main_loop;

// WPEPlatform.
mod display;
mod event;
mod view;

// WPE WebKit.
mod address;
mod application;
mod download;
mod filter_store;
mod network_session;
mod page_request;
mod settings;
mod user_content;
mod web_view;

// What the extension runtime (extensions/) adds: the default web context
// and its security manager, a URI scheme served by Danube, user scripts and
// style sheets in named worlds, script message handlers that answer, user
// messages to and from the web process extension, and JavaScript run in a
// page from here.
mod context;
mod script_message;
mod uri_scheme;

// GDBus, for the desktop's notifications: calls on the session bus with
// arguments built from [`Var`]s, and signals as [`Arg`]s.
mod bus;

// A page's file upload, its notifications, and finding text in it.
mod find;
mod notification;

pub use application::Application;
pub use bus::{Arg, Bus, Method, Var};
pub use context::WebContext;
pub use display::Display;
pub use download::Download;
pub use event::{Event, Pointer};
pub use filter_store::{Filter, FilterStore};
pub use find::FindController;
pub use folders::Folders;
pub use main_loop::{idle_add, source_remove, timeout_add, MainLoop};
pub use network_session::NetworkSession;
pub use notification::Notification;
pub use page_request::{FileChooserRequest, PermissionRequest, PolicyDecision};
pub use script_message::Reply;
pub use settings::Settings;
pub use uri_scheme::URISchemeRequest;
pub use user_content::{Frames, UserContentManager, UserScript, UserStyleSheet};
pub use view::{Buffer, View};
pub use web_view::WebView;

use cstrings::{cpath, cstring, string};
use finish::take_error;
use thread::WebKitThread;

// GLib's TRUE, FALSE and G_PRIORITY_DEFAULT are macros bindgen leaves
// out; their values have been these since GLib 1.
const FALSE: gboolean = 0;
const G_PRIORITY_DEFAULT: std::ffi::c_int = 0;

fn gbool(b: bool) -> gboolean {
    gboolean::from(b)
}
