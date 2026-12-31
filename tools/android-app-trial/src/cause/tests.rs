use super::*;
use crate::result::Opening;

struct Made;

impl Made {
    fn trial(app: &str, outcome: Outcome, said: &str) -> Trial {
        let mut trial = Trial::new(app);
        trial.came_to(Opening::new(outcome, 1, vec![said.to_owned()]));
        trial
    }

    fn trials() -> Vec<Trial> {
        vec![
            Self::trial("fdroid/a", Outcome::Ended, "F/DEBUG   ( 9): signal 11"),
            Self::trial("fdroid/b", Outcome::NoWindow, ""),
            Self::trial("izzy/c", Outcome::Empty, "F/DEBUG   ( 9): signal 6"),
            Self::trial("fdroid/d", Outcome::Opened, ""),
            Self::trial("fdroid/e", Outcome::Untested, "HTTP 502"),
            Self::trial("fdroid/f", Outcome::Empty, Windows::hidden()),
            Self::trial("fdroid/g", Outcome::Empty, Windows::hidden()),
            Self::trial("fdroid/h", Outcome::Empty, Windows::hidden()),
            Self::trial("appgallery/i", Outcome::NoWindow, ""),
            Self::trial("play/j", Outcome::NoWindow, ""),
        ]
    }
}

#[test]
fn the_way_in_which_the_most_apps_fail_is_next() {
    let next = |tried: &[&str]| {
        let cause = Cause::of(Made::trials(), tried)?;
        Some((cause.fault.slug(), cause.trials.len()))
    };
    assert_eq!(next(&[]), Some(("crash", 2)));
    assert_eq!(next(&["crash"]), Some(("no-window", 1)));
    assert_eq!(next(&["crash", "no-window"]), None);
}

#[test]
fn an_agent_gets_the_apps_and_what_was_logged() {
    let out = std::env::temp_dir().join(format!("android-cause-{}", std::process::id()));
    Cause::of(Made::trials(), &[]).unwrap().write(&out).unwrap();
    let read = |name: &str| fs::read_to_string(out.join(name)).unwrap();
    assert_eq!(read("cause"), "crash");
    assert_eq!(
        read("apps.md"),
        "- `fdroid/a` closes by itself\n- `izzy/c` shows an empty window\n"
    );
    assert!(read("text.txt").contains("signal 6"));
    fs::remove_dir_all(&out).unwrap();
}
