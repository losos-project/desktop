use super::Cause;
use crate::result::Trial;

fn trials() -> Vec<Trial> {
    let trial = |id: &str, parts: &str| {
        let json = format!(
            r#"{{"app": {{"id": "{id}", "version": "1", "commit": "", "runtime": "", "megabytes": 0}},
                "verdict": {{"is": "ours", "of": [{parts}]}}, "wavers": false,
                "install_seconds": 1, "openings": []}}"#
        );
        serde_json::from_str(&json).unwrap()
    };
    vec![
        trial("a", r#""launcher""#),
        trial("b", r#""allocator""#),
        trial("c", r#""launcher""#),
        trial("d", r#""system-calls""#),
        trial("e", r#""system-calls""#),
        trial("f", r#""system-calls""#),
        trial("g", r#""allocator", "overrides""#),
    ]
}

#[test]
fn the_part_that_breaks_the_most_apps_is_next() {
    let next = |tried: &[&str]| {
        let cause = Cause::of(trials(), tried)?;
        Some((cause.part.slug(), cause.trials.len()))
    };
    assert_eq!(next(&[]), Some(("launcher".to_owned(), 2)));
    assert_eq!(next(&["launcher"]), Some(("allocator".to_owned(), 1)));
    assert_eq!(next(&["launcher", "allocator"]), None);
}
