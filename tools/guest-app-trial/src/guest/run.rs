//! Other programs, which may wait forever for an answer that nobody gives.

use std::{
    fs::{self, File},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use app_trial::Failure;

pub struct Run;

impl Run {
    /// What it prints, if it ends well within so many minutes.
    pub fn within(command: &mut Command, minutes: u64) -> Result<String, Failure> {
        let name = command.get_program().display().to_string();
        let printed = std::env::temp_dir().join("guest-app-trial-printed.txt");
        let output = File::create(&printed)?;
        let mut process = command
            .stdin(Stdio::null())
            .stdout(output.try_clone()?)
            .stderr(output)
            .spawn()
            .map_err(|error| format!("{name}: {error}"))?;
        let started = Instant::now();
        let status = loop {
            if let Some(status) = process.try_wait()? {
                break status;
            }
            if started.elapsed() > Duration::from_mins(minutes) {
                process.kill()?;
                process.wait()?;
                return Err(format!("{name} took more than {minutes} minutes").into());
            }
            thread::sleep(Duration::from_millis(200));
        };
        let printed = fs::read(&printed)?;
        let printed = String::from_utf8_lossy(&printed);
        if status.success() {
            return Ok(printed.trim().to_owned());
        }
        // Progress bars are letters too, but no words.
        let words = |line: &&str| line.chars().filter(|c| c.is_alphabetic()).count() > 5;
        let said = printed.split(['\n', '\r']).rfind(words);
        Err(format!("{name}: {status} {}", said.unwrap_or_default().trim()).into())
    }
}
