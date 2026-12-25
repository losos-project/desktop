//! The open tabs: finding one, bringing it to the front and closing it.

use super::{emit, runtime, Engine, Entry, TabChange};
use danube_shared::{Event, TabId};
use danube_webkit::{View, WebView};

impl Engine {
    pub(super) fn entry(&self, id: TabId) -> Option<&Entry> {
        self.tabs.iter().find(|e| e.id == id)
    }

    pub(super) fn page(&self, id: TabId) -> Option<&WebView> {
        self.entry(id).map(|e| &e.page)
    }

    pub(crate) fn view(&self, id: TabId) -> Option<View> {
        self.entry(id).map(|e| e.view.clone())
    }

    pub(crate) fn activate(&mut self, id: TabId) {
        if self.entry(id).is_none() {
            return;
        }
        let previous = self.active.replace(id);
        for entry in &self.tabs {
            entry.view.set_visible(entry.id == id && self.shown);
        }
        if let Some(old) = previous
            .filter(|old| *old != id)
            .and_then(|old| self.view(old))
        {
            self.set_focus(&old, false);
        }
        let view = self.view(id).expect("checked above");
        self.set_focus(&view, self.focused);
        emit(Event::Activated(id));
        runtime::notify(self, TabChange::Activated(id));
    }

    pub(crate) fn close(&mut self, id: TabId) {
        let Some(index) = self.tabs.iter().position(|e| e.id == id) else {
            return;
        };
        self.stop_keys(id, None);
        // Dropping the entry drops the view's last reference.
        drop(self.tabs.remove(index));
        if let Some(filters) = &self.filters {
            filters.borrow_mut().managers.remove(&id);
        }
        if self.active == Some(id) {
            self.active = None;
            // The neighbour to the right takes its place, as in most
            // browsers, or the one to the left at the end of the strip.
            let next = self
                .tabs
                .get(index)
                .or_else(|| self.tabs.last())
                .map(|e| e.id);
            if let Some(next) = next {
                self.activate(next);
            }
        }
        emit(Event::Closed(id));
        runtime::notify(self, TabChange::Closed(id));
        if self.tabs.is_empty() {
            // The last tab closed: the window goes too.
            self.main_loop.quit();
        }
    }

    /// Gives a view the page area's size and scale.
    pub(super) fn fit(&self, view: &View) {
        let (width, height, scale) = self.size;
        if let Some(toplevel) = view.toplevel() {
            toplevel.set_scale(scale);
            toplevel.resize(width, height);
        }
    }

    pub(crate) fn set_focus(&self, view: &View, focused: bool) {
        if let Some(toplevel) = view.toplevel() {
            toplevel.set_active(focused);
        }
        view.set_focused(focused);
    }
}
