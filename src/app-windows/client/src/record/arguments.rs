//! Reading what follows a step's name on its line.

use std::time::Duration;

/// How long a step waits when its line does not say.
const DEFAULT_WAIT: f64 = 10.0;

pub(super) fn seconds(arg: Option<&str>) -> Result<Duration, String> {
    let s = arg
        .map(str::parse::<f64>)
        .transpose()
        .map_err(|e| format!("not a number of seconds: {e}"))?;
    Ok(Duration::from_secs_f64(s.unwrap_or(DEFAULT_WAIT)))
}

pub(super) fn number(arg: Option<&str>) -> Result<f64, String> {
    arg.ok_or("a number is missing")?
        .parse()
        .map_err(|e| format!("not a number: {e}"))
}

/// `$NAME` in a step, as its value in this program's environment.
pub(super) fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let end = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        out.push_str(&std::env::var(&after[..end]).unwrap_or_default());
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// Text with an optional number of seconds after it.
pub(super) fn trailing_seconds(rest: &str) -> (String, Duration) {
    match rest.rsplit_once(' ') {
        Some((text, s)) if s.parse::<f64>().is_ok() => (
            text.trim().to_owned(),
            Duration::from_secs_f64(s.parse().unwrap()),
        ),
        _ => (
            rest.trim().to_owned(),
            Duration::from_secs_f64(DEFAULT_WAIT),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_name_environment_variables() {
        std::env::set_var("APP_WINDOWS_TEST_DIR", "/tmp/x");
        assert_eq!(expand("$APP_WINDOWS_TEST_DIR/a.pkg"), "/tmp/x/a.pkg");
        assert_eq!(expand("costs $5"), "costs ");
        assert_eq!(expand("plain"), "plain");
    }
}
