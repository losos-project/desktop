//! Changing a definition without losing anything a person or another program
//! wrote in it.

use std::ops::Range;

use roxmltree::Document;

use crate::{
    Error, Result,
    definition::{Backing, Definition, Element},
};

/// A definition being changed.
pub struct Edit<'a> {
    xml: &'a str,
    changes: Vec<(Range<usize>, String)>,
}

impl<'a> Edit<'a> {
    fn new(xml: &'a str) -> Edit<'a> {
        Edit {
            xml,
            changes: Vec::new(),
        }
    }

    /// The definition with an UUID, and a MAC address on every network card.
    ///
    /// # Errors
    /// It is not readable.
    pub fn complete(xml: &str, uuid: &str) -> Result<String> {
        let document = Document::parse(xml)?;
        let domain = Element(document.root_element());
        let mut edit = Edit::new(xml);
        if domain.child("uuid").and_then(Element::text).is_none() {
            let name = domain
                .child("name")
                .ok_or_else(|| Error::Definition("it has no <name>".to_owned()))?;
            edit.after(name, format!("\n  <uuid>{uuid}</uuid>"));
        }
        let devices = domain.child("devices").into_iter();
        let cards = devices.flat_map(|devices| devices.each("interface"));
        for (index, card) in cards.enumerate() {
            if card.child("mac").is_none()
                && let Some(source) = card.child("source")
            {
                let mac = Edit::mac(uuid, index);
                edit.after(source, format!("\n      <mac address='{mac}'/>"));
            }
        }
        Ok(edit.done())
    }

    /// What is recorded of a machine that runs: its vsock address and the
    /// computer's end of each of its network cards.
    ///
    /// # Errors
    /// It is not readable.
    pub fn running(xml: &str, cid: Option<u32>, ports: &[String]) -> Result<String> {
        let document = Document::parse(xml)?;
        let mut edit = Edit::new(xml);
        let Some(devices) = Element(document.root_element()).child("devices") else {
            return Ok(xml.to_owned());
        };
        if let (Some(cid), Some(vsock)) = (cid, devices.child("vsock")) {
            let element = format!("<cid auto='no' address='{cid}'/>");
            match vsock.child("cid") {
                Some(old) => edit.changes.push((old.0.range(), element)),
                None => edit.changes.push((
                    vsock.0.range(),
                    format!("<vsock model='virtio'>{element}</vsock>"),
                )),
            }
        }
        for (card, port) in devices.each("interface").zip(ports) {
            let element = format!("<target dev='{port}'/>");
            match (card.child("target"), card.child("source")) {
                (Some(old), _) => edit.changes.push((old.0.range(), element)),
                (None, Some(source)) => edit.after(source, element),
                (None, None) => {}
            }
        }
        Ok(edit.done())
    }

    /// The definition whose `index`th disk is written to be a layer over
    /// `layers`, the topmost first.
    ///
    /// # Errors
    /// It is not readable.
    pub fn layered(xml: &str, index: usize, layers: &[Backing]) -> Result<String> {
        let document = Document::parse(xml)?;
        let mut edit = Edit::new(xml);
        let source = Element(document.root_element())
            .child("devices")
            .and_then(|devices| devices.each("disk").nth(index))
            .and_then(|disk| disk.child("source"))
            .ok_or_else(|| Error::Definition("a disk is nowhere".to_owned()))?;
        let store = layers.iter().rev().fold(String::new(), |under, layer| {
            let path = layer.place.path().replace('&', "&amp;");
            let path = path.replace('<', "&lt;").replace('\'', "&apos;");
            format!(
                "\n      <backingStore type='file'><format type='{}'/>\
                 <source file='{path}'/>{under}</backingStore>",
                layer.image.name()
            )
        });
        edit.after(source, store);
        Ok(edit.done())
    }

    fn after(&mut self, element: Element, text: String) {
        let end = element.0.range().end;
        self.changes.push((end..end, text));
    }

    /// Whichever change is last in the text goes first, so that the places
    /// of the others stay what they were.
    fn done(mut self) -> String {
        self.changes.sort_by_key(|(range, _)| range.start);
        let mut text = self.xml.to_owned();
        for (range, change) in self.changes.into_iter().rev() {
            text.replace_range(range, &change);
        }
        text
    }

    /// A MAC address of QEMU's, from the machine's UUID, so that a definition
    /// made again without one has the same.
    fn mac(uuid: &str, index: usize) -> String {
        let digits = |from: usize| {
            uuid.bytes()
                .filter(u8::is_ascii_hexdigit)
                .skip(from)
                .take(8)
                .filter_map(|digit| char::from(digit).to_digit(16))
                .fold(0u32, |sum, digit| (sum << 4) | digit)
        };
        let mixed = digits(0) ^ digits(8) ^ digits(16) ^ digits(24);
        let number = mixed.wrapping_add(u32::try_from(index).unwrap_or_default());
        let [_, a, b, c] = number.to_be_bytes();
        format!("52:54:00:{a:02x}:{b:02x}:{c:02x}")
    }
}

impl Definition {
    /// The MAC addresses of its network cards.
    pub fn macs(&self) -> impl Iterator<Item = &str> {
        let cards = self.devices.cards.iter();
        cards.filter_map(|card| card.mac.as_deref())
    }
}
