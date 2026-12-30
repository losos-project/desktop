use std::os::unix::fs::FileExt;

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use windows_card_protocol::{Page, Place};
use windows_card_shared_memory::Stretch;

use super::{Memory, Pages};

const fn place(offset: u64, size: u64) -> Place {
    Place::new(1, offset, size)
}

#[test]
fn pages_are_found_by_their_cookies() {
    let file = memfd_create("windows", MemfdFlags::CLOEXEC).unwrap();
    ftruncate(&file, 6 * Page::Large.bytes()).unwrap();
    let memory = Memory(file.into());
    let cookies = [[1; 16], [2; 16]];
    memory
        .0
        .write_at(&cookies[0], 4 * Page::Large.bytes())
        .unwrap();
    // One that does not start a large page is no cookie.
    memory.0.write_at(&cookies[1], 4096).unwrap();
    assert_eq!(memory.find(&cookies).unwrap(), None);
    memory.0.write_at(&cookies[1], 0).unwrap();
    let pages = Pages(vec![4 * Page::Large.bytes(), 0]);
    assert_eq!(memory.find(&cookies).unwrap(), Some(pages));
}

#[test]
fn neighbours_are_one_stretch() {
    let large = Page::Large.bytes();
    let pages = Pages(vec![4 * large, 5 * large, 0]);
    let size = 2 * large + 1;
    assert_eq!(
        pages.stretches(place(65536, size)).unwrap(),
        [
            Stretch::new(4 * large + 65536, 2 * large - 65536),
            Stretch::new(0, 65536 + 4096),
        ]
    );
}

#[test]
fn a_place_outside_the_section_is_none() {
    let pages = Pages(vec![0]);
    for place in [
        place(0, Page::Large.bytes() + 1),
        place(0, 0),
        place(1, 4096),
        place(u64::MAX - 4095, 4096),
        place(4096, u64::MAX),
    ] {
        assert_eq!(pages.stretches(place), None);
    }
}
