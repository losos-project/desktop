//! Filing a report of a failed install on GitHub.
use losos_installer::report;

use crate::fake_github::fake_github;
use crate::scratch::Scratch;

fn a_report() -> report::Report {
    let failure = report::Failure {
        step: "Downloading and writing the system".into(),
        position: (3, 4),
        message: "oras failed (exit status: 1)".into(),
        log: ["$ oras pull", "Error: connection reset"]
            .map(String::from)
            .into(),
        disk: "QEMU HARDDISK, 21.5 GB".into(),
    };
    report::build(&failure, &report::System::default(), &[])
}

#[test]
fn a_report_signs_in_then_files_an_issue() {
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
                (200, r#"{"access_token":"ghu_secret","token_type":"bearer"}"#.into())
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
    let target = report::Target {
        repo: "losos-project/desktop".into(),
        client_id: "Iv23liExample".into(),
        login: url.clone(),
        api: url,
    };
    let scratch = Scratch::new("report");
    let report = a_report();
    let (said, cancel) = (
        std::sync::Mutex::new(Vec::new()),
        std::sync::atomic::AtomicBool::new(false),
    );
    report::send(
        &target,
        &report,
        &report.with_note(report::NOTE_HEADING, "It stopped at 3%"),
        &scratch.0,
        &cancel,
        |p| said.lock().unwrap().push(p),
    )
    .unwrap();
    assert_eq!(
        said.into_inner().unwrap(),
        [
            report::Progress::SignIn {
                uri: "https://github.com/login/device".into(),
                code: "WDJB-MJHT".into(),
                expires: 900,
            },
            report::Progress::Sent {
                url: "https://github.com/losos-project/desktop/issues/7".into(),
                existing: false,
            },
        ]
    );
    let asked: Vec<_> = asked.try_iter().collect();
    assert_eq!(asked.len(), 5);
    // The sign-in never carries a token; the API always does.
    assert_eq!(asked[0].0, "POST /login/device/code");
    assert_eq!(asked[0].1, None);
    assert_eq!(asked[0].2, "client_id=Iv23liExample");
    assert!(asked[2].2.contains("device_code=dev"));
    assert!(asked[3].0.contains(&report.fingerprint));
    assert_eq!(asked[3].1.as_deref(), Some("Bearer ghu_secret"));
    let issue: serde_json::Value = serde_json::from_str(&asked[4].2).unwrap();
    assert_eq!(issue["title"], report.title);
    assert!(
        issue["body"]
            .as_str()
            .unwrap()
            .starts_with("**From the person installing:**\n\n> It stopped at 3%")
    );
    assert_eq!(asked[4].1.as_deref(), Some("Bearer ghu_secret"));
    // Nothing of the request is left behind.
    assert_eq!(std::fs::read_dir(&scratch.0).unwrap().count(), 0);
}

#[test]
fn the_same_failure_again_is_a_comment() {
    let report = a_report();
    let title = report.title.clone();
    let (url, asked) = fake_github(move |method, path| {
        match (method, path) {
        ("POST", "/login/device/code") => (
            200,
            r#"{"device_code":"dev","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","interval":0}"#.into(),
        ),
        ("POST", "/login/oauth/access_token") => (200, r#"{"access_token":"ghu_secret"}"#.into()),
        ("GET", _) => (
            200,
            serde_json::json!({"items": [{"number": 3, "title": title}]}).to_string(),
        ),
        ("POST", "/repos/losos-project/desktop/issues/3/comments") => (
            201,
            r#"{"html_url":"https://github.com/losos-project/desktop/issues/3#issuecomment-1"}"#.into(),
        ),
        _ => (404, r#"{"message":"Not Found"}"#.into()),
    }
    });
    let target = report::Target {
        repo: "losos-project/desktop".into(),
        client_id: "Iv23liExample".into(),
        login: url.clone(),
        api: url,
    };
    let scratch = Scratch::new("report-again");
    let said = std::sync::Mutex::new(Vec::new());
    let cancel = std::sync::atomic::AtomicBool::new(false);
    report::send(&target, &report, &report.body, &scratch.0, &cancel, |p| {
        said.lock().unwrap().push(p);
    })
    .unwrap();
    assert_eq!(
        said.into_inner().unwrap()[1],
        report::Progress::Sent {
            url: "https://github.com/losos-project/desktop/issues/3#issuecomment-1".into(),
            existing: true,
        }
    );
    assert_eq!(asked.try_iter().count(), 4);
}

#[test]
fn a_declined_sign_in_says_so() {
    let (url, _asked) = fake_github(|method, path| {
        match (method, path) {
        ("POST", "/login/device/code") => (
            200,
            r#"{"device_code":"dev","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","interval":0}"#.into(),
        ),
        _ => (200, r#"{"error":"access_denied"}"#.into()),
    }
    });
    let target = report::Target {
        repo: "losos-project/desktop".into(),
        client_id: "Iv23liExample".into(),
        login: url.clone(),
        api: url,
    };
    let scratch = Scratch::new("report-declined");
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let report = a_report();
    let error =
        report::send(&target, &report, &report.body, &scratch.0, &cancel, |_| {}).unwrap_err();
    assert!(error.contains("declined"), "{error}");
}
