//! The window's picture of `WebKit`, kept from its events.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use gpui::RenderImage;

use crate::frame::Frame;
use crate::library::Page;
use crate::shared::{Event, ExtensionInfo, KeyAsk, PermissionAsk, Tab, TabId};

#[derive(Default)]
pub struct State {
    /// In opening order, which derisk's menus list them in.
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
    /// The last frame each tab rendered.
    pub frames: HashMap<TabId, Arc<RenderImage>>,
    /// Frames replaced or gone, for the window to drop from the GPU.
    pub retired: Vec<Arc<RenderImage>>,
    pub hovered_link: Option<String>,
    pub permissions: VecDeque<PermissionAsk>,
    /// Sites asking for a security key, oldest first.
    pub keys: VecDeque<KeyAsk>,
    /// How many content blocker rule sets are in force, for the Page menu.
    pub filters: usize,
    /// The window's title, as last set and sent to derisk.
    pub title: String,
    /// The installed extensions, for the menus and the shortcuts.
    pub extensions: Vec<ExtensionInfo>,
    /// An extension's popup is open: its extension and size in logical
    /// pixels, drawn over the page's top right corner.
    pub popup: Option<(String, i32, i32)>,
    pub popup_frame: Option<Arc<RenderImage>>,
    /// The last search's matches, by tab: `None` inside for none.
    pub found: Option<(TabId, Option<u32>)>,
    /// The newest pages in the history, and the bookmarks.
    pub history: Vec<Page>,
    pub bookmarks: Vec<Page>,
}

impl State {
    pub fn tab(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// A frame as the image GPUI draws: WPE's bytes are the B, G, R, A
    /// order it keeps them in.
    fn image(frame: Frame) -> Option<Arc<RenderImage>> {
        let (width, height) = (frame.width(), frame.height());
        let buffer = image::RgbaImage::from_raw(width, height, frame.into_bgra())?;
        Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
    }

    /// Applies one event; `true` for one that changes the menus.
    pub fn apply(&mut self, event: Event) -> bool {
        match event {
            Event::Opened(tab) => self.tabs.push(tab),
            Event::Changed(tab) => {
                if let Some(t) = self.tab(tab.id) {
                    let crashed = t.crashed;
                    *t = Tab { crashed, ..tab };
                }
            }
            Event::LoadStarted(id) => {
                if let Some(t) = self.tab(id) {
                    t.crashed = false;
                    t.loading = true;
                }
                // The last search's matches were the old document's.
                if self.found.is_some_and(|(t, _)| t == id) {
                    self.found = None;
                }
            }
            Event::Crashed(id) => {
                if let Some(t) = self.tab(id) {
                    t.crashed = true;
                    t.loading = false;
                }
            }
            Event::Activated(id) => self.active = Some(id),
            Event::Closed(id) => {
                self.tabs.retain(|t| t.id != id);
                self.retired.extend(self.frames.remove(&id));
                self.permissions.retain(|p| p.tab != id);
                self.keys.retain(|k| k.tab != id);
                if self.active == Some(id) {
                    self.active = None;
                }
            }
            Event::Frame(id, frame) => {
                if let Some(image) = Self::image(frame) {
                    self.retired.extend(self.frames.insert(id, image));
                }
                return false;
            }
            Event::HoveredLink(link) => {
                self.hovered_link = link;
                return false;
            }
            Event::Permission(ask) => {
                self.permissions.push_back(ask);
                return false;
            }
            Event::PermissionDone(id) => {
                self.permissions.retain(|p| p.id != id);
                return false;
            }
            Event::Key(ask) => {
                self.keys.push_back(ask);
                return false;
            }
            Event::KeyStatus(id, status) => {
                if let Some(ask) = self.keys.iter_mut().find(|k| k.id == id) {
                    ask.status = status;
                }
                return false;
            }
            Event::KeyDone(id) => {
                self.keys.retain(|k| k.id != id);
                return false;
            }
            Event::Filters(n) => self.filters = n,
            Event::Extensions(list) => self.extensions = list,
            Event::PopupOpened { ext, width, height } => {
                self.popup = Some((ext, width, height));
                self.retired.extend(self.popup_frame.take());
                return false;
            }
            Event::PopupFrame(frame) => {
                self.retired.extend(self.popup_frame.take());
                self.popup_frame = Self::image(frame);
                return false;
            }
            Event::PopupClosed => {
                self.popup = None;
                self.retired.extend(self.popup_frame.take());
                return false;
            }
            Event::Found(id, count) => {
                self.found = Some((id, count));
                return false;
            }
            Event::Library { history, bookmarks } => {
                self.history = history;
                self.bookmarks = bookmarks;
            }
            // Handled by the window itself before they get here, or, for a
            // failed load, said better by the error page the tab shows.
            Event::Copied(_)
            | Event::Notice(_)
            | Event::ShowFind
            | Event::Quit
            | Event::LoadFailed { .. } => return false,
        }
        true
    }
}

impl Tab {
    /// What the window and its title call the tab: its title, else its
    /// host, else "New tab".
    pub fn label(&self) -> String {
        if !self.title.is_empty() {
            self.title.clone()
        } else if !self.uri.is_empty() && self.uri != "about:blank" {
            crate::config::host(&self.uri)
        } else {
            "New tab".into()
        }
    }
}
