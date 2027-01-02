//! What a computer announces about itself, before and after.

use super::*;

/// One question, and then `records`, each by its kind and data, with the
/// question's name for an owner.
fn packet(records: &[(u8, &[u8])]) -> Vec<u8> {
    let count = u8::try_from(records.len()).unwrap();
    let mut packet = vec![0, 0, 0x84, 0, 0, 1, 0, count, 0, 0, 0, 0];
    packet.extend_from_slice(b"\x02pc\x05local\0\0\x01\0\x01");
    for (kind, data) in records {
        packet.extend_from_slice(&[0xc0, 12, 0, *kind, 0x80, 1, 0, 0, 0, 120, 0]);
        packet.push(u8::try_from(data.len()).unwrap());
        packet.extend_from_slice(data);
    }
    packet
}

fn readdressed(mut packet: Vec<u8>) -> Vec<u8> {
    let (host, card) = (Ipv4Addr::new(10, 139, 0, 2), Ipv4Addr::new(192, 168, 1, 7));
    Readdress::run(&mut packet, host, card);
    packet
}

#[test]
fn the_hosts_address_becomes_the_cards() {
    let said = packet(&[(16, b"\x03a=b"), (1, &[10, 139, 0, 2])]);
    let heard = packet(&[(16, b"\x03a=b"), (1, &[192, 168, 1, 7])]);
    assert_eq!(readdressed(said), heard);
}

#[test]
fn nothing_else_changes() {
    // Another address, and the same four bytes in a text.
    let said = packet(&[(1, &[10, 139, 122, 1]), (16, &[10, 139, 0, 2])]);
    assert_eq!(readdressed(said.clone()), said);
}

#[test]
fn a_packet_cut_anywhere_is_passed_on() {
    let whole = packet(&[(1, &[10, 139, 0, 2])]);
    for length in 0..whole.len() {
        let cut = whole[..length].to_vec();
        assert_eq!(readdressed(cut.clone()), cut);
    }
}
