use std::ffi::OsString;

use super::Call;

fn parse(line: &str) -> miette::Result<Call> {
    Call::parse(line.split_whitespace().map(OsString::from))
}

#[test]
fn the_programs_own_words_are_not_read() {
    let call = parse("run --watch --image /nix/store/derisk derisk session --watch").unwrap();
    let Call::Run(run) = call else {
        panic!("{call:?}");
    };
    let said = format!("{run:?}");
    assert!(said.contains(r#"["session", "--watch"]"#), "{said}");
}

#[test]
fn what_is_missing_is_an_error() {
    for line in [
        "",
        "hold",
        "hold --image /image",
        "hold --glibc 2.42",
        "hold --image /image --glibc 2.42 more",
        "run --image /image",
        "run derisk session",
        "start",
    ] {
        assert!(parse(line).is_err(), "{line}");
    }
    assert!(parse("hold --image /image --glibc 2.42-51").is_ok());
    assert!(matches!(parse("failed"), Ok(Call::Failed)));
}
