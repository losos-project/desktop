//! losos-report's reports, against fixtures: nothing here reads this machine.
use losos_report::System;
use losos_report::problem::{self, Evidence, Problem, Thread, Unit};
use serde_json::json;

fn system() -> System {
    System {
        release: "20261028.120000, x86_64".into(),
        firmware: "UEFI".into(),
        ..System::default()
    }
}

#[test]
fn a_process_is_found_in_its_unit() {
    let app = problem::unit_of(
        "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-derisk-org.gnome.Nautilus@2.service\n",
    )
    .unwrap();
    assert_eq!(app.name, "app-derisk-org.gnome.Nautilus@2.service");
    assert!(app.user);
    let system = problem::unit_of("0::/system.slice/NetworkManager.service\n").unwrap();
    assert_eq!(system.name, "NetworkManager.service");
    assert!(!system.user);
    // The user's manager itself is a system unit.
    let manager =
        problem::unit_of("0::/user.slice/user-1000.slice/user@1000.service/init.scope\n").unwrap();
    assert_eq!(manager.name, "init.scope");
    assert!(manager.user);
    assert_eq!(problem::unit_of("0::/\n"), None);
}

#[test]
fn requests_name_their_problem() {
    assert_eq!(
        Problem::parse(
            &json!({"request": "report", "kind": "not_responding", "app": "org.foo", "pid": 42, "seconds": 9})
        ),
        Ok(Problem::NotResponding {
            app: "org.foo".into(),
            pid: Some(42),
            seconds: 9
        })
    );
    assert_eq!(
        Problem::parse(&json!({"kind": "failed", "unit": "foo.service", "user": false})),
        Ok(Problem::Failed {
            unit: "foo.service".into(),
            user: false
        })
    );
    assert_eq!(
        Problem::parse(
            &json!({"kind": "stuck", "app": "org.derisk.settings", "action": "Pairing headphones", "seconds": 30})
        ),
        Ok(Problem::Stuck {
            app: "org.derisk.settings".into(),
            action: "Pairing headphones".into(),
            seconds: 30,
            pid: None
        })
    );
    assert!(Problem::parse(&json!({"kind": "stuck", "app": "org.foo"})).is_err());
    assert!(Problem::parse(&json!({"kind": "melted"})).is_err());
    assert!(Problem::parse(&json!({})).is_err());
}

#[test]
fn a_hung_window_lists_its_threads_and_its_journal() {
    let problem = Problem::NotResponding {
        app: "org.gnome.Nautilus".into(),
        pid: Some(4242),
        seconds: 12,
    };
    let evidence = Evidence {
        unit: Some(Unit {
            name: "app-derisk-org.gnome.Nautilus@2.service".into(),
            user: true,
            state: vec!["ActiveState=active".into(), "SubState=running".into()],
        }),
        threads: vec![
            Thread {
                id: 4242,
                name: "nautilus".into(),
                state: 'S',
                waiting_in: "futex_wait_queue".into(),
            },
            Thread {
                id: 4250,
                name: "pool-spawner".into(),
                state: 'D',
                waiting_in: "nfs_wait_bit_killable".into(),
            },
        ],
        journal: vec!["[ 12.0] nautilus[4242]: mounting 10.0.0.5:/export".into()],
    };
    let report = problem::build(&problem, &system(), &evidence);
    assert!(
        report
            .title
            .starts_with("org.gnome.Nautilus stopped responding ["),
        "{}",
        report.title
    );
    assert!(report.title.ends_with(&format!("[{}]", report.fingerprint)));
    assert!(report.body.contains("got no reply for 12 s"));
    assert!(report.body.contains("| App | org.gnome.Nautilus |"));
    assert!(
        report
            .body
            .contains("| Unit | app-derisk-org.gnome.Nautilus@2.service |")
    );
    assert!(report.body.contains("Threads (2)"));
    assert!(
        report
            .body
            .contains("4250 D pool-spawner     nfs_wait_bit_killable")
    );
    assert!(report.body.contains("SubState=running"));
    // Addresses come out of the journal too.
    assert!(report.body.contains("mounting [IP]:/export"));
    assert!(!report.body.contains("10.0.0.5"));
}

#[test]
fn every_instance_of_a_failed_unit_is_one_problem() {
    let failed = |unit: &str| {
        let problem = Problem::Failed {
            unit: unit.into(),
            user: true,
        };
        let evidence = Evidence {
            unit: Some(Unit {
                name: unit.into(),
                user: true,
                state: vec!["Result=exit-code".into(), "ExecMainStatus=1".into()],
            }),
            ..Evidence::default()
        };
        problem::build(&problem, &system(), &evidence)
    };
    let one = failed("app-derisk-org.foo@1.service");
    let two = failed("app-derisk-org.foo@7.service");
    assert_eq!(one.fingerprint, two.fingerprint);
    assert!(
        one.title
            .starts_with("app-derisk-org.foo@.service failed (exit-code) ["),
        "{}",
        one.title
    );
    assert!(
        one.body
            .contains("The user service **app-derisk-org.foo@1.service** failed: `exit-code`.")
    );
    assert_ne!(one.fingerprint, failed("other.service").fingerprint);
}

#[test]
fn a_stuck_action_says_what_it_was_doing_and_fits_on_github() {
    let problem = Problem::Stuck {
        app: "org.derisk.settings".into(),
        action: "Pairing headphones".into(),
        seconds: 30,
        pid: Some(1),
    };
    let evidence = Evidence {
        journal: (0..5000)
            .map(|i| format!("line {i} {}", "x".repeat(80)))
            .collect(),
        ..Evidence::default()
    };
    let report = problem::build(&problem, &system(), &evidence);
    assert!(
        report
            .title
            .starts_with("org.derisk.settings: \"Pairing headphones\" never finished [")
    );
    assert!(report.body.contains("still running after 30 s"));
    assert!(report.body.contains("Journal of the process"));
    assert!(report.body.contains("line 4999 "));
    assert!(report.body.contains("earlier lines left out"));
    assert!(report.body.len() < 65_536);
}
