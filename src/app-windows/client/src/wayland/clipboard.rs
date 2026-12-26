//! The clipboard's text, both ways.

use std::io::{Read, Write};

use app_windows_protocol::{Clipboard, Message};
use smithay_client_toolkit::{
    data_device_manager::{
        data_device::DataDeviceHandler,
        data_offer::{DataOfferHandler, DragOffer},
        data_source::DataSourceHandler,
        WritePipe,
    },
    reexports::client::{
        protocol::{
            wl_data_device::WlDataDevice, wl_data_device_manager::DndAction,
            wl_data_source::WlDataSource, wl_surface::WlSurface,
        },
        Connection, QueueHandle,
    },
};

use super::App;

/// MIME types that carry plain text, best first.
const TEXT: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

impl App {
    /// Puts the guest's clipboard on this desktop's, once a window here has
    /// the keyboard to take it with.
    pub(super) fn offer_clipboard(&mut self) {
        let (Some(data), Some(device), Some((_, serial))) = (&self.data, &self.device, self.focus)
        else {
            return;
        };
        if !self.offer_pending {
            return;
        }
        let source = data.create_copy_paste_source(&self.qh, TEXT.to_vec());
        source.set_selection(device, serial);
        self.source = Some(source);
        self.offer_pending = false;
    }
}

impl DataDeviceHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataDevice,
        _: f64,
        _: f64,
        _: &WlSurface,
    ) {
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}

    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let Some(offer) = self
            .device
            .as_ref()
            .and_then(|d| d.data().selection_offer())
        else {
            return;
        };
        let Some(mime) = offer.with_mime_types(|types| {
            TEXT.iter()
                .find(|t| types.iter().any(|m| m == *t))
                .map(ToString::to_string)
        }) else {
            return;
        };
        let Ok(mut pipe) = offer.receive(mime) else {
            return;
        };
        let (clipboard, link) = (self.clipboard.clone(), self.link.clone());
        // Read off this thread: the offer may be this program's own, whose
        // text this thread has to write.
        std::thread::spawn(move || {
            // What a program offers is its own say; it gets 16 MiB of ours.
            let limit = 16 << 20;
            let mut text = String::new();
            if (&mut pipe)
                .take(limit + 1)
                .read_to_string(&mut text)
                .is_err()
                || text.len() as u64 > limit
            {
                return;
            }
            let mut last = clipboard.lock().unwrap();
            if last.as_deref() != Some(text.as_str()) {
                *last = Some(text.clone());
                link.send(Message::Clipboard(Clipboard { text }));
            }
        });
    }
}

impl DataOfferHandler for App {
    fn source_actions(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }
    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }
}

impl DataSourceHandler for App {
    fn accept_mime(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: Option<String>,
    ) {
    }

    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: String,
        mut pipe: WritePipe,
    ) {
        let text = self.clipboard.lock().unwrap().clone().unwrap_or_default();
        std::thread::spawn(move || {
            let _ = pipe.write_all(text.as_bytes());
        });
    }

    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.source.as_ref().is_some_and(|s| s.inner() == source) {
            self.source = None;
        }
    }

    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}
