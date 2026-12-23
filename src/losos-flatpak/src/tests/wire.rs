use crate::{Address, Helper, Size, Tag, Token};

#[test]
fn every_frame_comes_back_as_it_was() {
    let mut wire = Vec::new();
    for tag in Tag::ALL {
        tag.send(&mut wire, b"payload").unwrap();
    }
    let mut input = wire.as_slice();
    for tag in Tag::ALL {
        let frame = Tag::receive(&mut input).unwrap();
        assert_eq!(frame, Some((tag, b"payload".to_vec())));
    }
    assert_eq!(Tag::receive(&mut input).unwrap(), None);
    assert!(Tag::receive(&mut [b'?', 0, 0, 0, 0].as_slice()).is_err());
}

#[test]
fn a_size_comes_back_as_it_was() {
    let size = Size {
        rows: 24,
        columns: 300,
    };
    assert_eq!(Size::decode(&size.encode()), Some(size));
    assert_eq!(Size::decode(&[0; 3]), None);
}

#[test]
fn only_a_token_is_a_token() {
    let token = Token::new().unwrap();
    assert_ne!(token, Token::new().unwrap());
    assert_eq!(Token::parse(&format!("{}\n", token.text())), Some(token));
    for bad in ["", "1234", "../../../../../../../../etc/pass"] {
        assert_eq!(Token::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn the_address_is_the_running_machines() {
    let xml = "<domain><devices><vsock model='virtio'><cid auto='yes' address='7'/>\
               </vsock></devices></domain>";
    assert_eq!(Address::of(xml), Some(Address(7)));
    // Off, it has none.
    assert_eq!(Address::of(&xml.replace(" address='7'", "")), None);
}

#[test]
fn a_new_helper_never_meets_an_old_one() {
    let (old, new) = (Helper::of(b"old".to_vec()), Helper::of(b"new".to_vec()));
    assert_ne!(old.path, new.path);
}
