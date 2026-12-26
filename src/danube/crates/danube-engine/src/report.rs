//! What the window is told of a page: its tab's state, its frames, and the
//! history and bookmarks.

use tracing::{trace, warn};

use super::{emit, Engine};
use danube_shared::{frame::Frame, library::Library, CanGo, Event, Tab, TabId};
use danube_webkit::{Buffer, WebView};

impl Engine {
    /// Tells the window the history and bookmarks.
    pub(super) fn library_changed(&self) {
        library_event(&self.library.borrow());
    }
}

/// The tab's state, read from its page.
pub(super) fn refresh(page: &WebView, id: TabId) -> Tab {
    Tab {
        id,
        title: page.title(),
        uri: page.uri(),
        progress: page.estimated_load_progress(),
        loading: page.is_loading(),
        can_go: CanGo {
            back: page.can_go_back(),
            forward: page.can_go_forward(),
        },
        secure: page.is_secure(),
        crashed: false,
    }
}

/// A rendered frame, copied out for the window.
pub(super) fn frame(buffer: &Buffer, id: TabId) {
    let (width, height) = (buffer.width(), buffer.height());
    trace!(tab = id, width, height, "frame");
    let pixels = match buffer.pixels() {
        Ok(pixels) => pixels,
        Err(error) => {
            warn!(error, "cannot read a frame");
            return;
        }
    };
    if width == 0 || height == 0 {
        return;
    }
    if let Some(image) = Frame::from_buffer(pixels, width, height) {
        emit(Event::Frame(id, image));
    }
}

/// How many of the newest pages the History menu lists.
const RECENT: usize = 15;

pub(super) fn library_event(library: &Library) {
    emit(Event::Library {
        history: library.history.iter().take(RECENT).cloned().collect(),
        bookmarks: library.bookmarks.clone(),
    });
}
