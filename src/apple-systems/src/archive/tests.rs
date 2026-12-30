//! Directories made here, laid out as a zip's.

use super::*;

impl Entry {
    /// A file that is not compressed.
    pub fn stored(size: u64, checksum: u32) -> Self {
        Self {
            start: 0,
            packed: size,
            size,
            checksum,
            is_compressed: false,
        }
    }
}

/// A line of a directory: a stored file whose sizes and place are `large`.
fn line(name: &str, large: [u64; 3], packed_size: u32) -> Vec<u8> {
    let mut line = b"PK\x01\x02".to_vec();
    line.resize(46, 0);
    line[16..20].copy_from_slice(&7_u32.to_le_bytes());
    line[20..24].copy_from_slice(&packed_size.to_le_bytes());
    line[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    line[28] = u8::try_from(name.len()).unwrap();
    line[42..46].copy_from_slice(&u32::MAX.to_le_bytes());
    line.extend_from_slice(name.as_bytes());
    let numbers: Vec<u8> = large
        .iter()
        .filter(|&&number| number != u64::from(packed_size))
        .flat_map(|number| number.to_le_bytes())
        .collect();
    // An unrelated field first, as archivers write.
    let mut extra = vec![9, 0, 2, 0, 1, 1, 1, 0];
    extra.extend_from_slice(&u16::try_from(numbers.len()).unwrap().to_le_bytes());
    extra.extend_from_slice(&numbers);
    line[30] = u8::try_from(extra.len()).unwrap();
    line.extend_from_slice(&extra);
    line
}

#[test]
fn finds_files_past_four_gigabytes() {
    let mut directory = line("first", [1, 2, 3], u32::MAX);
    let big = 8_388_608_000;
    directory.extend(line("system.dmg.aea", [big, big, 5_000_000_000], u32::MAX));
    directory.extend(line("small", [900, 77, 6_000_000_000], 77));
    let system = Archive::search(&directory, "system.dmg.aea").unwrap();
    assert_eq!(
        system,
        Entry {
            start: 5_000_000_000,
            packed: big,
            size: big,
            checksum: 7,
            is_compressed: false,
        }
    );
    let small = Archive::search(&directory, "small").unwrap();
    assert_eq!(
        (small.size, small.packed, small.start),
        (900, 77, 6_000_000_000)
    );
    assert_eq!(Archive::search(&directory, "missing"), None);
}

#[test]
fn a_cut_directory_has_nothing() {
    let directory = line("system", [1, 2, 3], u32::MAX);
    for length in 0..directory.len() {
        assert_eq!(Archive::search(&directory[..length], "system"), None);
    }
}
