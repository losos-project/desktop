use crate::{
    digest::Digest,
    error::Error,
    lead::Part,
    locale::Locale,
    play::{
        delivery::Delivery,
        device::Device,
        rpc::Rpc,
        session::Session,
        wire::{Fields, Message},
    },
};

struct Made;

impl Made {
    fn answer(status: u64, app: &Message) -> Vec<u8> {
        let delivery = Message::default().number(1, status).message(2, app);
        let payload = Message::default().message(21, &delivery);
        Message::default().message(1, &payload).done()
    }

    fn app() -> Message {
        let digest = "A".repeat(43);
        let split = Message::default()
            .bytes(1, "config.x86_64")
            .number(2, 7)
            .bytes(5, "https://a/split")
            .bytes(9, &digest);
        Message::default()
            .number(1, 9)
            .bytes(3, "https://a/base")
            .bytes(19, &digest)
            .message(15, &split)
    }
}

#[test]
fn numbers_and_messages_are_read_back() {
    let inner = Message::default().number(2, u64::MAX).number(300, 128);
    let bytes = Message::default().message(5, &inner).bytes(1, "a").done();
    let inner = Fields::of(&bytes).at(&[5]).unwrap();
    assert_eq!(
        (inner.number(2), inner.number(300)),
        (Some(u64::MAX), Some(128))
    );
    assert_eq!(Fields::of(&bytes).text(1), Some("a"));
    // Cut off: what is left is not a message, and nothing panics.
    for end in 0..bytes.len() {
        let _ = Fields::of(&bytes[..end])
            .at(&[5])
            .map(|inner| inner.number(300));
    }
}

#[test]
fn a_free_app_has_its_file_and_its_splits() {
    let parts = Delivery::read(&Made::answer(1, &Made::app())).unwrap();
    let urls: Vec<_> = parts.iter().map(Part::url).collect();
    assert_eq!(urls, ["https://a/base", "https://a/split"]);
    assert!(parts.iter().all(|part| !part.is(Digest::of(b"another"))));
}

#[test]
fn what_google_play_keeps_to_itself_is_said() {
    let read = |status, app| Delivery::read(&Made::answer(status, &app));
    assert!(matches!(
        read(2, Message::default()),
        Err(Error::NotForGuest)
    ));
    assert!(matches!(
        read(3, Message::default()),
        Err(Error::SignedInOnly)
    ));
    let bare = Message::default().bytes(3, "https://a/base");
    assert!(read(1, bare).is_err(), "a file without a digest");
}

/// Google Play answers 400 to a value its lists do not have.
#[test]
fn the_phone_is_described_in_google_plays_numbers() {
    let text = "fingerprint=a/b:16\nsdk=36\nabis=x86_64,arm64-v8a\nplay-code=1\ncores=4\n";
    let device = Device::read(text).unwrap();
    let checkin = Session::checkin(&device, &Locale::named("sk_SK.UTF-8"));
    let phone = Fields::of(&checkin).at(&[18]).unwrap();
    let numbers = [1, 2, 3, 4, 21].map(|field| phone.number(field));
    assert_eq!(numbers, [Some(3), Some(2), Some(1), Some(2), Some(4)]);
    let abis: Vec<_> = phone.all(11).collect();
    let known = [b"x86_64".as_slice(), b"arm64-v8a"].map(Fields::of);
    assert_eq!(abis, known);
    assert_eq!(Fields::of(&checkin).text(6), Some("sk_SK"));
    assert!(Device::read("sdk=36\n").is_err());
}

#[test]
fn a_language_goes_into_an_address_only_as_letters() {
    let locale = Locale::named("sk&x=1_SK");
    assert_eq!((locale.language(), locale.country()), ("en", "US"));
}

#[test]
fn answers_come_back_under_their_question() {
    let text = ")]}'\n\n[[\"wrb.fr\",\"Ws7gDc\",\"[1,[2]]\",null,null,null,\"losos@a.b\"],\
                [\"di\",5]]\n25\n[[\"e\",4]]\n";
    let answers = Rpc::answers(text).unwrap();
    assert_eq!(answers["a.b"], serde_json::json!([1, [2]]));
}
