//! The popup: a hidden view whose frames go to the window, which draws them
//! over the page and sends the person's input back.

use super::{Engine, Kind, Runtime};
use crate::emit;
use danube_shared::{frame::Frame, input::Input, Event};
use danube_webkit::Buffer;

impl Runtime {
    /// The popup's size, in logical pixels: Chrome's largest.
    const POPUP: (i32, i32) = (400, 600);

    pub(super) fn popup_path(&self, ext: &str) -> Option<String> {
        let loaded = self.loaded(ext)?;
        match &loaded.popup {
            Some(popup) => Some(popup.clone()).filter(|p| !p.is_empty()),
            None => loaded
                .manifest
                .action
                .as_ref()
                .and_then(|a| a.popup.clone())
                .filter(|p| !p.is_empty()),
        }
    }

    pub(super) fn open_popup(&mut self, e: &mut Engine, ext: &str) {
        self.close_popup(e);
        let Some(path) = self.popup_path(ext) else {
            return;
        };
        let url = Self::absolute(ext, &path);
        let serial = self.open_view(ext, Kind::Popup, &url);
        self.popup = Some(serial);
        let Some(view) = self.view(serial) else {
            return;
        };
        let (width, height) = Self::POPUP;
        let scale = e.size.2;
        if let Some(toplevel) = view.view.toplevel() {
            toplevel.set_scale(scale);
            toplevel.resize(width, height);
        }
        view.view
            .on_buffer_rendered(move |_, buffer| popup_frame(buffer));
        view.view.set_visible(true);
        Engine::set_focus(&view.view, true);
        if let Some(tab) = e.active.and_then(|id| e.view(id)) {
            Engine::set_focus(&tab, false);
        }
        emit(Event::PopupOpened {
            ext: ext.to_owned(),
            width,
            height,
        });
    }

    pub(super) fn close_popup(&mut self, e: &mut Engine) {
        let Some(serial) = self.popup.take() else {
            return;
        };
        self.close_view(serial);
        emit(Event::PopupClosed);
        if let Some(tab) = e.active.and_then(|id| e.view(id)) {
            Engine::set_focus(&tab, e.focused);
        }
    }

    pub(super) fn popup_input(&mut self, e: &mut Engine, inputs: &[Input]) {
        let Some(view) = self
            .popup
            .and_then(|s| self.view(s))
            .map(|v| v.view.clone())
        else {
            return;
        };
        for input in inputs {
            e.input(&view, input);
        }
    }
}

fn popup_frame(buffer: &Buffer) {
    let (width, height) = (buffer.width(), buffer.height());
    let Ok(pixels) = buffer.pixels() else { return };
    if width == 0 || height == 0 {
        return;
    }
    if let Some(image) = Frame::from_buffer(pixels, width, height) {
        emit(Event::PopupFrame(image));
    }
}
