//! What a CONNECT looks like on the wire, and how a refusal reads.

use super::*;

#[test]
fn writes_a_connect_for_each_kind_of_target() {
    // A stream that answers success with a bound IPv4 address and
    // records what was written.
    struct Wire {
        written: Vec<u8>,
        answer: io::Cursor<Vec<u8>>,
    }
    impl Read for Wire {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.answer.read(buf)
        }
    }
    impl Write for Wire {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let ok = || io::Cursor::new(vec![5, 0, 0, 1, 0, 0, 0, 0, 0, 0]);

    let mut w = Wire {
        written: vec![],
        answer: ok(),
    };
    connect(&mut w, &Target::Name("a.onion".into(), 1080)).unwrap();
    assert_eq!(
        w.written,
        [&[5, 1, 0, 3, 7][..], b"a.onion", &[4, 56]].concat()
    );

    let mut w = Wire {
        written: vec![],
        answer: ok(),
    };
    connect(&mut w, &Target::Addr("1.2.3.4:443".parse().unwrap())).unwrap();
    assert_eq!(w.written, [5, 1, 0, 1, 1, 2, 3, 4, 1, 187]);

    let mut w = Wire {
        written: vec![],
        answer: ok(),
    };
    connect(&mut w, &Target::Addr("[2001:db8::1]:80".parse().unwrap())).unwrap();
    assert_eq!(w.written[3], 4);
    assert_eq!(w.written.len(), 4 + 16 + 2);

    let mut w = Wire {
        written: vec![],
        answer: io::Cursor::new(vec![5, 0xf2, 0, 1, 0, 0, 0, 0, 0, 0]),
    };
    let e = connect(&mut w, &Target::Name("a.onion".into(), 1)).unwrap_err();
    assert!(e.to_string().contains("introduction failed"), "{e}");
}
