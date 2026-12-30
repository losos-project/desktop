//! The questions to LosOS Repos, answered by one connection at a time.

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread::JoinHandle,
};

use super::Api;

/// Answers each request with the next of `answers` (status and body), and
/// returns the request lines and bodies it got.
fn serve(answers: Vec<(u16, &'static str)>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let served = std::thread::spawn(move || {
        answers
            .into_iter()
            .map(|(status, body)| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut asked = String::new();
                let mut buffer = [0; 4096];
                loop {
                    let read = stream.read(&mut buffer).unwrap();
                    asked.push_str(&String::from_utf8_lossy(&buffer[..read]));
                    let Some((head, sent)) = asked.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length: ")?
                                .parse()
                                .ok()
                        })
                        .unwrap_or(0);
                    if sent.len() >= length {
                        break;
                    }
                }
                write!(
                    stream,
                    "HTTP/1.1 {status} x\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
                asked
            })
            .collect()
    });
    (base, served)
}

#[test]
fn asks_whose_token_it_is() {
    let (base, served) = serve(vec![(200, r#"{"data":{"me":{"login":"ada"}}}"#)]);
    let agent = ureq::agent();
    assert_eq!(Api::new(&agent, &base, "t0k").login().unwrap(), "ada");
    let asked = served.join().unwrap().remove(0);
    assert!(asked.starts_with("POST /api/graphql "), "{asked}");
    assert!(asked.contains("token t0k"), "{asked}");
}

#[test]
fn a_refused_token_is_said_so() {
    let refused = r#"{"data":null,"errors":[{"message":"no","extensions":{"status":401}}]}"#;
    let (base, _served) = serve(vec![(200, refused)]);
    let agent = ureq::agent();
    let error = Api::new(&agent, &base, "t0k").login().unwrap_err();
    assert_eq!(error.message, "LosOS Repos did not accept that token.");
}

#[test]
fn makes_a_repository_that_is_missing() {
    let missing = r#"{"data":null,"errors":[{"message":"no","extensions":{"status":404}}]}"#;
    let (base, served) = serve(vec![
        (200, missing),
        (200, r#"{"data":{"repoCreate":{"name":"notes"}}}"#),
    ]);
    let agent = ureq::agent();
    Api::new(&agent, &base, "t")
        .ensure("ada", "notes", "Notes")
        .unwrap();
    let asked = served.join().unwrap();
    assert!(asked[1].contains("repoCreate") && asked[1].contains(r#""private":true"#));
}

#[test]
fn an_older_box_is_asked_the_old_way() {
    let (base, served) = serve(vec![(404, ""), (404, ""), (201, "{}")]);
    let agent = ureq::agent();
    Api::new(&agent, &base, "t")
        .ensure("ada", "notes", "Notes")
        .unwrap();
    let asked = served.join().unwrap();
    assert!(asked[1].starts_with("GET /api/v1/repos/ada/notes "));
    assert!(asked[2].starts_with("POST /api/v1/user/repos "));
}
