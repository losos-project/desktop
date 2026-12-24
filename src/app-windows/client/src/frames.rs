//! Pictures on their way from the decoders to whoever shows them: one
//! mailbox for each open window, which keeps only the newest.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use memory::{Memory, Share};

pub mod memory;

/// A decoded picture, rows of `stride` bytes, four per pixel in B, G, R, X
/// order, which is `wl_shm`'s XRGB8888 on a little-endian machine.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub pixels: Vec<u8>,
    /// What `pixels` takes of the memory for pictures.
    pub _share: Share,
}

/// Pictures to show, the newest for each open window.
#[derive(Default)]
pub struct Frames {
    pub memory: Memory,
    open: Mutex<HashMap<u32, Arc<Mailbox>>>,
}

impl Frames {
    /// Gives a window that opened its mailbox. Window numbers are the
    /// guest's to choose, so past more than a person has use for, the rest
    /// get none.
    pub fn open(&self, window: u32) {
        let mut open = self.open.lock().unwrap();
        if open.len() < 512 {
            open.entry(window).or_default();
        }
    }

    /// Takes the window's mailbox away, and what is in it. A picture still
    /// being decoded for it has nowhere to go and is dropped.
    pub fn close(&self, window: u32) {
        if let Some(mailbox) = self.open.lock().unwrap().remove(&window) {
            mailbox.close();
        }
    }

    /// The window's mailbox, while the window is open.
    pub fn mailbox(&self, window: u32) -> Option<Arc<Mailbox>> {
        self.open.lock().unwrap().get(&window).cloned()
    }

    /// The window's newest picture, if one came since the last take.
    pub fn take(&self, window: u32) -> Option<Picture> {
        self.mailbox(window)?.take()
    }
}

/// Where one window's decoder leaves its pictures.
#[derive(Default)]
pub struct Mailbox(Mutex<Held>);

#[derive(Default)]
enum Held {
    #[default]
    Nothing,
    Newest(Picture),
    /// The window closed; nothing is kept for it any more.
    Closed,
}

impl Mailbox {
    /// Whether the mailbox was empty, so whoever shows it needs telling.
    pub fn put(&self, picture: Picture) -> bool {
        let mut held = self.0.lock().unwrap();
        let empty = matches!(*held, Held::Nothing);
        if !matches!(*held, Held::Closed) {
            *held = Held::Newest(picture);
        }
        empty
    }

    fn take(&self) -> Option<Picture> {
        let mut held = self.0.lock().unwrap();
        match std::mem::take(&mut *held) {
            Held::Newest(picture) => Some(picture),
            Held::Nothing => None,
            Held::Closed => {
                *held = Held::Closed;
                None
            }
        }
    }

    fn close(&self) {
        *self.0.lock().unwrap() = Held::Closed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Frames {
        fn picture(&self, width: u32) -> Picture {
            let stride = width as usize * 4;
            Picture {
                width,
                height: 1,
                stride,
                pixels: vec![0; stride],
                _share: self.memory.reserve(stride).unwrap(),
            }
        }
    }

    #[test]
    fn keeps_the_newest_picture() {
        let frames = Frames::default();
        frames.open(7);
        let mailbox = frames.mailbox(7).unwrap();
        assert!(mailbox.put(frames.picture(1)));
        assert!(!mailbox.put(frames.picture(2)));
        assert_eq!(frames.memory.taken(), 8);
        assert_eq!(frames.take(7).unwrap().width, 2);
        assert!(frames.take(7).is_none());
        assert_eq!(frames.memory.taken(), 0);
    }

    #[test]
    fn a_picture_for_a_closed_window_is_dropped() {
        let frames = Frames::default();
        frames.open(7);
        let late = frames.mailbox(7).unwrap();
        assert!(late.put(frames.picture(1)));
        frames.close(7);
        assert!(!late.put(frames.picture(1)));
        assert_eq!(frames.memory.taken(), 0);
        // The same number again is another window, not the old one's.
        frames.open(7);
        assert!(!late.put(frames.picture(1)));
        assert!(frames.take(7).is_none());
        assert_eq!(frames.memory.taken(), 0);
    }

    #[test]
    fn only_so_many_windows_get_pictures() {
        let frames = Frames::default();
        (0..600).for_each(|window| frames.open(window));
        assert_eq!((0..600).filter_map(|w| frames.mailbox(w)).count(), 512);
    }
}
