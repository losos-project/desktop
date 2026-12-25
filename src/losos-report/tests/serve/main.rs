//! losos-report's protocol, against a stand-in for GitHub on 127.0.0.1:
//! nothing here reads this machine.

use std::io::{BufReader, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use losos_report::problem::{self, Evidence, Problem};
use losos_report::serve::{self, Config};
use losos_report::{System, Target};
use serde_json::{Value, json};

mod github;

use github::fake_github;

/// Captures what `run` writes, for the test to read as it comes.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sink {
    fn events(&self) -> Vec<Value> {
        String::from_utf8_lossy(&self.0.lock().unwrap())
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// Waits for an event named `name`, at most ten seconds.
    fn wait_for(&self, name: &str) -> Value {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(event) = self.events().into_iter().find(|e| e["event"] == name) {
                return event;
            }
            assert!(Instant::now() < until, "no {name} in {:?}", self.events());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn written(problem: &Problem) -> losos_report::Report {
    problem::build(problem, &System::default(), &Evidence::default())
}

#[test]
fn without_an_app_to_sign_in_with_nothing_is_offered() {
    let config = Config {
        target: None,
        scratch: std::env::temp_dir(),
    };
    let sink = Sink::default();
    let input = br#"{"request":"report","kind":"failed","unit":"foo.service"}"#;
    serve::run(&config, &input[..], sink.clone(), written);
    let events = sink.events();
    assert_eq!(events[0], json!({"event": "hello", "report": null}));
    assert_eq!(events[1]["event"], "report_failed");
}

#[test]
fn a_report_is_shown_then_signed_in_for_and_filed() {
    let polls = std::sync::atomic::AtomicUsize::new(0);
    let (url, asked) = fake_github(move |method, path| {
        match (method, path) {
        ("POST", "/login/device/code") => (
            200,
            r#"{"device_code":"dev","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":900,"interval":0}"#.into(),
        ),
        ("POST", "/login/oauth/access_token") => {
            if polls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                (200, r#"{"error":"authorization_pending"}"#.into())
            } else {
                (200, r#"{"access_token":"ghu_secret"}"#.into())
            }
        }
        ("GET", p) if p.starts_with("/search/issues?q=") => (200, r#"{"items":[]}"#.into()),
        ("POST", "/repos/losos-project/desktop/issues") => (
            201,
            r#"{"number":7,"html_url":"https://github.com/losos-project/desktop/issues/7"}"#.into(),
        ),
        _ => (404, r#"{"message":"Not Found"}"#.into()),
    }
    });
    let scratch = tempdir();
    let config = Config {
        target: Some(Target {
            repo: "losos-project/desktop".into(),
            client_id: "Iv23liExample".into(),
            login: url.clone(),
            api: url,
        }),
        scratch: scratch.clone(),
    };
    let sink = Sink::default();
    let (reader, mut writer) = std::io::pipe().unwrap();
    let served = {
        let sink = sink.clone();
        std::thread::spawn(move || serve::run(&config, BufReader::new(reader), sink, written))
    };
    assert_eq!(
        sink.wait_for("hello"),
        json!({"event": "hello", "report": "losos-project/desktop"})
    );
    writeln!(
        writer,
        r#"{{"request":"report","kind":"stuck","app":"org.derisk.settings","action":"Adding a user","seconds":30}}"#
    )
    .unwrap();
    let shown = sink.wait_for("report");
    assert_eq!(shown["repository"], "losos-project/desktop");
    let title = shown["title"].as_str().unwrap().to_owned();
    assert!(
        title.contains("\"Adding a user\" never finished"),
        "{title}"
    );
    writeln!(
        writer,
        r#"{{"request":"report_send","note":"Clicked Add twice"}}"#
    )
    .unwrap();
    assert_eq!(
        sink.wait_for("report_sign_in"),
        json!({"event": "report_sign_in", "uri": "https://github.com/login/device", "code": "WDJB-MJHT"})
    );
    assert_eq!(
        sink.wait_for("reported"),
        json!({"event": "reported", "url": "https://github.com/losos-project/desktop/issues/7", "existing": false})
    );
    drop(writer);
    served.join().unwrap();
    let asked: Vec<_> = asked.try_iter().collect();
    let issue: Value = serde_json::from_str(&asked.last().unwrap().2).unwrap();
    assert_eq!(issue["title"], title);
    assert!(
        issue["body"]
            .as_str()
            .unwrap()
            .starts_with("**From the person using it:**\n\n> Clicked Add twice\n\n")
    );
    assert_eq!(
        asked.last().unwrap().1.as_deref(),
        Some("Bearer ghu_secret")
    );
    let _ = std::fs::remove_dir_all(scratch);
}

fn tempdir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "losos-report-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
