//! Reading the box's schizo policy and following it with a stand-in switch.

use losos_login_bridge::schizo::{apply, local, Local, Policy};
use serde_json::json;

/// A fresh empty directory under the system temp dir, removed on drop.
/// The crate carries no tempfile dependency, so this mirrors join.rs's
/// own test files.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "losos-schizo-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed),
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn join(&self, name: &str) -> std::path::PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reads_the_local_flag() {
    let dir = Scratch::new("flag");
    let flag = dir.join("schizo");
    assert_eq!(local(&flag), Local::Off);
    std::fs::write(&flag, "on\n").unwrap();
    assert_eq!(local(&flag), Local::On);
    std::fs::write(&flag, "off").unwrap();
    assert_eq!(local(&flag), Local::Off);
}

#[test]
fn parses_the_policy_and_reads_past_the_duress_parts() {
    // The box sends more than this computer follows; the extra keys,
    // the duress hash and the wipe order among them, are ignored.
    let policy: Policy = serde_json::from_value(json!({
        "on": true,
        "full": true,
        "since": 10,
        "duress": "$argon2id$v=19$...",
        "wipe": "wipe_abcd",
        "peers": [
            { "id": "box", "name": "box", "onion": "aaaa.onion" },
            { "id": "c1", "name": "laptop", "onion": "bbbb.onion" }
        ]
    }))
    .unwrap();
    assert!(policy.on);
    assert_eq!(policy.peers.len(), 2);
    assert_eq!(policy.peers[0].id, "box");
}

#[test]
fn apply_runs_the_switch_only_on_a_change() {
    let dir = Scratch::new("apply");
    let flag = dir.join("schizo");
    // A switch that records each call and sets the flag, so apply's
    // "only on a change" is checked without the real gateway.
    let log = dir.join("calls");
    let script = dir.join("switch");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$1\" >> '{log}'\nif [ \"$1\" = on ]; then echo on > '{flag}'; else echo off > '{flag}'; fi\n",
            log = log.display(),
            flag = flag.display(),
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let switch = script.to_str().unwrap();
    let on = Policy {
        on: true,
        peers: Vec::new(),
    };
    let off = Policy::default();

    // Off → on runs the switch; a second on, now matching, does not.
    assert!(apply(&on, &flag, switch).unwrap());
    assert!(!apply(&on, &flag, switch).unwrap());
    // On → off runs it again.
    assert!(apply(&off, &flag, switch).unwrap());
    let calls = std::fs::read_to_string(&log).unwrap();
    assert_eq!(calls, "on\noff\n");
}

#[test]
fn apply_reports_a_failing_switch() {
    let dir = Scratch::new("fail");
    let flag = dir.join("schizo");
    let err = apply(
        &Policy {
            on: true,
            peers: Vec::new(),
        },
        &flag,
        "/does/not/exist",
    )
    .unwrap_err();
    assert!(!err.message.is_empty());
}
