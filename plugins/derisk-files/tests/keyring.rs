//! Keys found in keyring files.

use derisk_files::Keyring;

struct Bytes;

impl Bytes {
    /// A public key in an old packet, as `GnuPG` writes it.
    fn key() -> [u8; 5] {
        [0x98, 3, 4, 5, 6]
    }

    /// A signature and `GnuPG`'s own trust packet.
    fn rest() -> [u8; 7] {
        [0x88, 1, 9, 0xb0, 2, 0, 3]
    }
}

#[test]
fn finds_the_key_whatever_gnupg_puts_beside_it() {
    let key = Bytes::key();
    assert_eq!(Keyring::of(&key).only_key(), Some(&key[2..]));
    let imported = [&key[..], &Bytes::rest()].concat();
    assert_eq!(Keyring::of(&imported).only_key(), Some(&key[2..]));
}

#[test]
fn reads_every_form_of_length() {
    let long = vec![7; 300];
    for head in [
        vec![0x99, 1, 44],
        vec![0x9a, 0, 0, 1, 44],
        vec![0xc6, 192, 108],
        vec![0xc6, 255, 0, 0, 1, 44],
    ] {
        let file = [head, long.clone()].concat();
        assert_eq!(Keyring::of(&file).only_key(), Some(&long[..]));
    }
    assert_eq!(Keyring::of(&[0xc6, 1, 8]).only_key(), Some(&[8][..]));
}

#[test]
fn two_keys_none_and_no_keyring_give_no_key() {
    let key = Bytes::key();
    for bytes in [
        [key, key].concat(),
        Bytes::rest().to_vec(),
        Vec::new(),
        // Cut off, of unknown length, and GnuPG's other kind of file.
        key[..4].to_vec(),
        vec![0x9b, 1, 2],
        vec![0xc6, 224, 1],
        b"\0\0\0 \x01\x01\0\x02KBXf".to_vec(),
    ] {
        assert_eq!(Keyring::of(&bytes).only_key(), None, "{bytes:?}");
    }
}
