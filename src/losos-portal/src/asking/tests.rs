use super::*;

/// A session that says `said` to whoever asks, and what it was asked.
fn session(said: &'static str) -> (UnixStream, thread::JoinHandle<Value>) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let heard = thread::spawn(move || {
        let mut lines = BufReader::new(ours.try_clone().unwrap()).lines();
        let asked = lines.next().unwrap().unwrap();
        (&ours).write_all(said.as_bytes()).unwrap();
        // It stays until the question is taken back.
        assert!(lines.next().is_none());
        serde_json::from_str(&asked).unwrap()
    });
    (theirs, heard)
}

fn question(secret: &Value) -> Value {
    json!({"title": "May it?", "fields": [{"id": "name", "secret": secret}]})
}

#[test]
fn an_answer_goes_all_the_way_back() {
    let said = "{\"ok\":true}\n{\"event\":\"answer\"}\n";
    let (session, heard) = session(said);
    let (relay, host) = UnixStream::pair().unwrap();
    let (portal, derisk) = UnixStream::pair().unwrap();
    let asked = question(&json!(false));
    let request = json!({"method": "question", "question": asked});
    let asking = Asking::of(&request).unwrap();
    let carried = thread::spawn(move || asking.carry(relay, portal));
    let helper = thread::spawn(move || {
        let mut input = host.try_clone().unwrap();
        assert_eq!(read_json::<Request>(&mut input)?, Request::Question);
        Asking::ask(input, host, || Ok(session))
    });
    let mut lines = BufReader::new(derisk.try_clone().unwrap()).lines();
    assert_eq!(lines.next().unwrap().unwrap(), "{\"ok\":true}");
    assert_eq!(lines.next().unwrap().unwrap(), "{\"event\":\"answer\"}");
    // derisk's portal has its answer, and everyone goes home.
    derisk.shutdown(std::net::Shutdown::Write).unwrap();
    assert_eq!(heard.join().unwrap(), request);
    helper.join().unwrap().unwrap();
    let _ = carried.join().unwrap();
}

#[test]
fn the_portal_machine_asks_for_no_password() {
    for secret in [json!(true), json!("true"), json!(1)] {
        let mut input = Vec::new();
        write_json(&mut input, &question(&secret)).unwrap();
        let mut out = Vec::new();
        Asking::ask(io::Cursor::new(input), &mut out, || {
            panic!("the session was asked")
        })
        .unwrap();
        let said: Value = read_json(&mut out.as_slice()).unwrap();
        assert_eq!(said["ok"], false);
    }
    for fields in [json!("none"), json!([["secret"]])] {
        let question = json!({"fields": fields});
        assert!(!Asking { question }.is_allowed());
    }
}

#[test]
fn only_a_question_is_one() {
    assert!(Asking::of(&json!({"method": "state"})).is_none());
    assert!(Asking::of(&json!({"method": "question", "question": {}})).is_some());
}
