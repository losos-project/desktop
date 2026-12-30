use std::collections::BTreeMap;

use windows_card_protocol::{Page, Place};

/// The memory of one program, in sections that no other program sees.
#[derive(Debug)]
pub struct Heap<S> {
    sections: BTreeMap<u32, Chunk<S>>,
}

#[derive(Debug)]
struct Chunk<S> {
    section: S,
    size: u64,
    /// What is in use, by where it starts.
    used: BTreeMap<u64, u64>,
}

/// Sizes in a section.
#[repr(u64)]
enum Size {
    /// Windows maps parts of a section from multiples of this.
    Step = 1 << 16,
    /// How large a new section is at least, so that small memory shares one.
    Small = 2 * Page::Large.bytes(),
}

impl<S> Heap<S> {
    pub const fn new() -> Self {
        Self {
            sections: BTreeMap::new(),
        }
    }

    /// The size of a new section for `size` bytes.
    pub fn section_for(size: u64) -> u64 {
        size.max(Size::Small as u64)
            .next_multiple_of(Page::Large.bytes())
    }

    pub fn add(&mut self, number: u32, section: S, size: u64) {
        let chunk = Chunk {
            section,
            size,
            used: BTreeMap::new(),
        };
        self.sections.insert(number, chunk);
    }

    /// Finds room for `size` bytes in a section that there is.
    pub fn take(&mut self, size: u64) -> Option<(Place, &S)> {
        let room = size.checked_next_multiple_of(Size::Step as u64)?;
        let (section, offset) = self
            .sections
            .iter()
            .find_map(|(&number, chunk)| Some((number, chunk.gap(room)?)))?;
        let chunk = self.sections.get_mut(&section)?;
        chunk.used.insert(offset, room);
        Some((Place::new(section, offset, size), &chunk.section))
    }

    /// Takes a place back. If its section is empty now and is one of the
    /// large ones, or there is another empty one, it goes: its number.
    pub fn put_back(&mut self, place: Place) -> Option<u32> {
        let chunk = self.sections.get_mut(&place.section())?;
        chunk.used.remove(&place.offset());
        if !chunk.used.is_empty() {
            return None;
        }
        let keep = chunk.size <= Size::Small as u64
            && self
                .sections
                .values()
                .filter(|chunk| chunk.used.is_empty())
                .count()
                == 1;
        (!keep).then(|| {
            self.sections.remove(&place.section());
            place.section()
        })
    }

    pub fn has(&self, number: u32) -> bool {
        self.sections.contains_key(&number)
    }

    pub fn numbers(&self) -> impl Iterator<Item = u32> + '_ {
        self.sections.keys().copied()
    }
}

impl<S> Chunk<S> {
    /// Where the first `room` free bytes start.
    fn gap(&self, room: u64) -> Option<u64> {
        let mut start = 0;
        for (&offset, &size) in &self.used {
            if offset - start >= room {
                return Some(start);
            }
            start = offset + size;
        }
        (self.size - start >= room).then_some(start)
    }
}

#[cfg(test)]
mod tests;
