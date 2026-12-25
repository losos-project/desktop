use super::*;

fn query(name: &str, qtype: u16) -> Vec<u8> {
    super::query([0x12, 0x34], name, qtype).unwrap()
}

#[test]
fn writes_a_query() {
    let mut expected = vec![0x12, 0x34, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    expected.extend_from_slice(b"\x03ads\x07example\x00\x00\x1c\x00\x01");
    assert_eq!(query("ads.example", TYPE_AAAA), expected);
    assert_eq!(super::query([0, 0], &"a".repeat(256), TYPE_A), None);
}

#[test]
fn frames_only_what_two_bytes_can_measure() {
    assert_eq!(framed(b"abc").unwrap(), b"\x00\x03abc");
    assert_eq!(framed(&vec![0; 65535]).unwrap()[..2], [0xff, 0xff]);
    assert!(framed(&vec![0; 65536]).is_err());
}

#[test]
fn answers_aaaa_with_zero() {
    let q = query("ads.example.com", TYPE_AAAA);
    let answer = blocked(&q, &question(&q).unwrap());
    let mut record = vec![0xc0, 12, 0, 28, 0, 1, 0, 0, 1, 44, 0, 16];
    record.extend_from_slice(&[0; 16]);
    assert_eq!(answer[q.len()..], record);
}

#[test]
fn reads_the_question() {
    let q = query("Ads.Example.com", TYPE_A);
    let question = question(&q).unwrap();
    assert_eq!(question.name, "ads.example.com");
    assert_eq!(question.qtype, TYPE_A);
}

#[test]
fn answers_a_with_zero() {
    let q = query("ads.example.com", TYPE_A);
    let answer = blocked(&q, &question(&q).unwrap());
    assert_eq!(&answer[0..2], &[0x12, 0x34]);
    assert_eq!(answer[2] & 0x80, 0x80);
    assert_eq!(answer[3] & 0x0f, 0);
    assert_eq!(u16::from_be_bytes([answer[6], answer[7]]), 1);
    assert_eq!(&answer[answer.len() - 4..], &[0, 0, 0, 0]);
}

#[test]
fn answers_other_types_with_nothing() {
    let q = query("ads.example.com", 16);
    let answer = blocked(&q, &question(&q).unwrap());
    assert_eq!(u16::from_be_bytes([answer[6], answer[7]]), 0);
    assert_eq!(answer.len(), q.len());
}

#[test]
fn ignores_responses_and_garbage() {
    let mut q = query("example.com", TYPE_A);
    q[2] |= 0x80;
    assert_eq!(question(&q), None);
    assert_eq!(question(&[1, 2, 3]), None);
    assert_eq!(question(&query("example.com", TYPE_A)[..20]), None);
}
