use super::name::Name;
use super::*;

/// A network with one box on it.
struct Network;

impl Network {
    fn name(parts: &[&str]) -> Vec<u8> {
        let mut name = Vec::new();
        for part in parts {
            name.push(u8::try_from(part.len()).unwrap());
            name.extend(part.as_bytes());
        }
        name.push(0);
        name
    }

    fn service() -> Vec<u8> {
        Self::name(&["_losos", "_tcp", "local"])
    }

    fn instance() -> Vec<u8> {
        Self::name(&["Matt's box.v2", "_losos", "_tcp", "local"])
    }

    fn record(name: &[u8], kind: Kind, says: &[u8]) -> Record {
        let size = u16::try_from(says.len()).unwrap();
        let mut record = name.to_vec();
        record.extend(kind.number().to_be_bytes());
        record.extend(1_u16.to_be_bytes());
        record.extend(4500_u32.to_be_bytes());
        record.extend(size.to_be_bytes());
        record.extend(says);
        Record::read(record).unwrap()
    }

    fn question(name: &[u8], kind: u16) -> Vec<u8> {
        let mut packet = vec![7, 9, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        packet.extend(name);
        packet.extend(kind.to_be_bytes());
        packet.extend([0x80, 1]);
        packet
    }
}

impl Lookup for Network {
    fn records(&self, name: &Name, kind: Kind) -> Vec<Record> {
        let computer = Self::name(&["mattbox", "local"]);
        let place = [&[0, 0, 0, 0, 0, 80], computer.as_slice()].concat();
        let (name, says) = match (name.to_string().as_str(), kind) {
            ("_losos._tcp.local", Kind::Service) => (Self::service(), Self::instance()),
            (r"Matt's\032box\.v2._losos._tcp.local", Kind::Place) => (Self::instance(), place),
            ("mattbox.local", Kind::Address) => (computer, vec![192, 168, 1, 7]),
            _ => return Vec::new(),
        };
        vec![Self::record(&name, kind, &says)]
    }
}

#[test]
fn a_service_is_answered_with_where_it_is() {
    let asked = Asked::read(&Network::question(&Network::service(), 12));
    let answers = Nearby::answers(&asked[0], true, &Network);
    let [answer] = answers.as_slice() else {
        panic!("{answers:?}");
    };
    // The question's number and the question, one answer and what goes with it.
    assert_eq!(answer[..12], [7, 9, 0x84, 0, 0, 1, 0, 1, 0, 0, 0, 2]);
    assert!(answer[12..].starts_with(&Network::service()));
    assert!(answer.ends_with(&[0, 0, 0, 10, 0, 4, 192, 168, 1, 7]));

    // Who listens to the group gets neither, and may keep it.
    let answer = &Nearby::answers(&asked[0], false, &Network)[0];
    assert_eq!(answer[..12], [0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 2]);
    assert!(answer.ends_with(&[0, 0, 0x11, 0x94, 0, 4, 192, 168, 1, 7]));
}

#[test]
fn a_name_that_nobody_has_gets_no_answer() {
    let stranger = Network::name(&["stranger", "local"]);
    let asked = Asked::read(&Network::question(&stranger, 1));
    assert_eq!(asked.len(), 1);
    let answers = Nearby::answers(&asked[0], true, &Network);
    assert_eq!(answers, Vec::<Vec<u8>>::new());
}

#[test]
fn only_what_is_on_the_local_network_can_be_asked_for() {
    let refused: [(&[&str], u16); 8] = [
        (&["example", "com"], 1),
        (&["local"], 1),
        (&["_services", "_dns-sd", "_udp", "local"], 12),
        (&["7", "1", "168", "192", "in-addr", "arpa"], 12),
        (&["mattbox", "local"], 12),
        (&["_tcp", "local"], 12),
        // Any record there is.
        (&["mattbox", "local"], 255),
        (&["mattbox", "local"], 33),
    ];
    for (parts, kind) in refused {
        let question = Network::question(&Network::name(parts), kind);
        assert_eq!(Asked::read(&question), [], "{parts:?} {kind}");
    }
}

#[test]
fn an_answer_or_half_a_question_is_not_one() {
    let question = Network::question(&Network::service(), 12);
    for length in 0..question.len() {
        assert_eq!(Asked::read(&question[..length]), [], "{length}");
    }
    let mut answer = question;
    answer[2] = 0x84;
    assert_eq!(Asked::read(&answer), []);
    // A name that goes on where it began.
    let round = Network::question(&[1, b'a', 0xc0, 12], 12);
    assert_eq!(Asked::read(&round), []);
}

#[test]
fn a_question_can_point_to_the_name_of_the_one_before() {
    let mut packet = Network::question(&Network::name(&["mattbox", "local"]), 1);
    packet[5] = 2;
    packet.extend([0xc0, 12, 0, 28, 0, 1]);
    let asked = Asked::read(&packet);
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0].name(), asked[1].name());
    assert_eq!(asked[1].kind(), Kind::LongAddress);
}

#[test]
fn the_socket_crosses_to_the_launcher() {
    let (ours, theirs) = UnixStream::pair().unwrap();
    Nearby::hand_over(&theirs).unwrap();
    let nearby = Nearby::take(&ours).unwrap().unwrap();
    assert_eq!(nearby.0.local_addr().unwrap().port(), 5353);
}
