//! What the phone's log says of one app.

use std::collections::HashSet;

/// The log, as `logcat -v brief` writes it: `E/Tag     ( 1234): text`.
pub struct Log(pub String);

impl Log {
    const KEPT: usize = 12;

    /// Why `package` ended or shows nothing, what ended it first.
    pub fn about(&self, package: &str) -> Vec<String> {
        let started = format!(":{package}/");
        let own: HashSet<&str> = self
            .0
            .lines()
            .filter_map(|line| {
                let (process, _) = line.split_once("Start proc ")?.1.split_once(&started)?;
                Some(process)
            })
            .collect();
        // Android writes down any program's crash under a process of its own,
        // so also those of the phone's parts, which say nothing of the app.
        let crashes: HashSet<&str> = self
            .0
            .lines()
            .filter(|line| Self::is_crash(line) && line.contains(package))
            .filter_map(Self::process)
            .collect();
        let mut said: Vec<&str> = self
            .0
            .lines()
            .filter(|line| {
                let process = Self::process(line).unwrap_or_default();
                if Self::is_crash(line) {
                    return crashes.contains(process);
                }
                let error = line.starts_with("E/") || line.starts_with("F/");
                Self::is_end(line, package)
                    || error && (own.contains(process) || line.contains(package))
            })
            .collect();
        said.sort_by_key(|line| {
            !(Self::is_crash(line)
                || line.contains("AndroidRuntime")
                || Self::is_end(line, package))
        });
        let short = |line: &str| line.chars().take(300).collect();
        said.into_iter().take(Self::KEPT).map(short).collect()
    }

    fn is_crash(line: &str) -> bool {
        line.starts_with("F/DEBUG")
    }

    fn is_end(line: &str, package: &str) -> bool {
        line.contains(package) && line.contains(" has died")
    }

    fn process(line: &str) -> Option<&str> {
        let (_, rest) = line.split_once('(')?;
        Some(rest.split_once(')')?.0.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_of_the_phones_own_parts_is_not_the_apps() {
        let log = Log("\
F/DEBUG   (10720): *** ***
F/DEBUG   (10720): Cmdline: /vendor/bin/hw/android.hardware.uwb-service
I/ActivityManager(  620): Start proc 15200:org.example.app/u0a205 for next-top-activity
E/other   (  700): no matter
E/guard   (15200): error 02
I/ActivityManager(  620): Process org.example.app (pid 15200) has died: fg TOP
"
        .to_owned());
        let said = log.about("org.example.app");
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].ends_with("has died: fg TOP"));
        assert!(said[1].ends_with("error 02"));
    }

    #[test]
    fn the_apps_own_crash_is_kept_whole() {
        let log = Log("\
F/DEBUG   ( 9): *** ***
F/DEBUG   ( 9): Cmdline: org.example.app
F/DEBUG   ( 9): signal 11
"
        .to_owned());
        assert_eq!(log.about("org.example.app").len(), 3);
    }
}
