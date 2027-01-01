//! What is known without a bus: how records, questions and times are read.

use std::time::Duration;

use crate::{
    clients::Clients,
    error::Refusal,
    question::{Kind, Reach},
    record::Record,
    rhythm::Rhythm,
    service::Service,
};

/// A name as DNS writes it.
fn name(labels: &[&str]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for label in labels {
        bytes.push(u8::try_from(label.len()).unwrap());
        bytes.extend(label.as_bytes());
    }
    bytes.push(0);
    bytes
}

fn pointer(said: &[u8]) -> Vec<u8> {
    let mut bytes = name(&["_ipp", "_tcp", "local"]);
    bytes.extend([0, 12, 0, 1, 0, 0, 17, 148]);
    bytes.extend(u16::try_from(said.len()).unwrap().to_be_bytes());
    bytes.extend(said);
    bytes
}

#[test]
fn a_record_names_its_service_as_it_was_announced() {
    let said = name(&["Nov\u{e1}k's (2nd. floor)", "_ipp", "_tcp", "local"]);
    let record = Record::read(3, &pointer(&said)).unwrap();
    assert_eq!(record.card(), 3);
    assert_eq!(record.said(), said);
    assert_eq!(
        record.service().as_deref(),
        Some("Nov\u{e1}k's (2nd. floor)")
    );
}

#[test]
fn a_broken_record_is_none() {
    let whole = pointer(&name(&["Office", "_ipp", "_tcp", "local"]));
    for size in 0..whole.len() {
        assert_eq!(Record::read(3, &whole[..size]), None, "{size} bytes");
    }
    let empty = Record::read(3, &pointer(&[])).unwrap();
    assert_eq!(empty.service(), None);
}

#[test]
fn only_services_of_the_local_network_are_asked_for() {
    assert_eq!(
        Kind::new("_ipp._tcp", "").unwrap().name(),
        "_ipp._tcp.local"
    );
    assert!(Kind::new("_sleep-proxy._udp", "local.").is_ok());
    assert_eq!(Kind::new("_ipp._tcp", "example.com"), Err(Refusal::Domain));
    for kind in ["", "_tcp", "ipp._tcp", "_._tcp", "_ipp._sctp", "_a._b._tcp"] {
        assert_eq!(Kind::new(kind, "local"), Err(Refusal::Type), "{kind}");
    }
}

#[test]
fn any_card_and_any_address_is_what_avahi_writes_as_minus_one() {
    let any = Reach::new(-1, -1);
    assert_eq!((any.card(), any.protocol(), any.flags()), (0, 0, 0b11000));
    let one = Reach::new(4, 1);
    assert_eq!((one.card(), one.protocol(), one.flags()), (4, 1, 0b10000));
}

#[test]
fn a_service_has_its_ipv4_address_first() {
    let long = (3, 10, [0xfd; 16].to_vec());
    let short = (3, 2, vec![192, 168, 1, 2]);
    let text = vec![b"rp=ipp/print".to_vec()];
    let place = |addresses: &[_]| {
        Service::new("office.local".into(), 631, addresses, text.clone())
            .map(|service| service.answer("Office", "_ipp._tcp"))
            .map(|answer| (answer.5, answer.6, answer.7, answer.8))
    };
    let computer = || "office.local".to_owned();
    assert_eq!(
        place(&[long.clone(), short]),
        Some((computer(), 0, "192.168.1.2".into(), 631))
    );
    let only_long = place(&[long]).unwrap();
    assert_eq!((only_long.0, only_long.1), (computer(), 1));
    assert_eq!(place(&[(3, 2, vec![1])]), None);
}

#[test]
fn a_program_ends_its_own_questions_and_nobody_elses() {
    let mut clients = Clients::default();
    let (path, wait) = clients.open(":1.5", "ServiceBrowser").unwrap();
    assert_eq!(path, "/Client1/ServiceBrowser1");
    let soon = Duration::from_millis(1);
    assert_eq!(clients.free(":1.6", &path), Err(Refusal::Object));
    assert!(clients.has(":1.5", &path) && wait.is_wanted_after(soon));
    assert_eq!(clients.free(":1.5", &path), Ok(()));
    assert!(!clients.has(":1.5", &path) && !wait.is_wanted_after(soon));

    let (_, wait) = clients.open(":1.5", "RecordBrowser").unwrap();
    clients.forget(":1.5");
    assert!(!wait.is_wanted_after(soon));
}

#[test]
fn a_program_has_so_many_questions_and_no_more() {
    let mut clients = Clients::default();
    let open = |clients: &mut Clients| clients.open(":1.5", "RecordBrowser").map(drop);
    let opened = (0..1000).take_while(|_| open(&mut clients).is_ok()).count();
    assert_eq!(opened, 512);
    assert_eq!(open(&mut clients), Err(Refusal::TooMany));
}

#[test]
fn the_network_is_asked_less_and_less_often() {
    let mut rhythm = Rhythm::default();
    let (mut time, mut asked) = (Duration::ZERO, Vec::new());
    while time < Duration::from_secs(100) {
        if rhythm.asks() {
            asked.push(time.as_secs());
        }
        time += rhythm.next();
    }
    assert_eq!(asked, [0, 1, 3, 7, 15, 31, 61, 91]);
}
