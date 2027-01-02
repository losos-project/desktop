//! The card that asks a question, and how an answer given elsewhere takes it
//! away.

use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use super::Question;
use crate::tool::Tool;

/// A question's card, for a setup that was not started from the app's page.
/// The file says which card it is while it is shown.
#[derive(Clone, Debug)]
pub struct Card(PathBuf);

/// What the file says: the `notify-send` that waits for the answer, and the
/// card's number once the desktop has given it one.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    asker: u32,
    number: Option<u32>,
}

impl Card {
    /// The card that `file` keeps track of.
    #[must_use]
    pub const fn at(file: PathBuf) -> Self {
        Self(file)
    }

    /// Asks `question` in `app`'s name and waits for the answer: none when
    /// the person cancels, or when the card is closed.
    ///
    /// # Errors
    /// When there is no card to show.
    pub fn ask(&self, app: &str, question: &Question) -> Result<Option<&'static str>, String> {
        let failed = |error: io::Error| format!("notify-send would not run: {error}");
        let mut asking = Command::new("notify-send")
            .args(question.words(app))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let asker = asking.id();
        // Without the file, only the card itself can answer.
        let _ = fs::write(&self.0, format!("{asker}\n"));
        let said = asking.stdout.take().map(BufReader::new);
        let mut said = said.into_iter().flat_map(BufReader::lines);
        if let Some(number) = said.next().and_then(Result::ok) {
            let _ = fs::write(&self.0, format!("{asker}\n{number}\n"));
        }
        let answer = said.next().and_then(Result::ok);
        let ended = asking.wait().map_err(failed);
        // It is not there when it could not be written.
        let _ = fs::remove_file(&self.0);
        ended?;
        Ok(answer.and_then(|answer| question.answer(answer.trim())))
    }

    /// Takes the card away: the question was answered elsewhere. One that the
    /// desktop has not shown after two seconds is no longer waited for.
    pub fn close(&self) {
        for _ in 0..20 {
            match self.shown() {
                Some(Shown { number: None, .. }) => thread::sleep(Duration::from_millis(100)),
                Some(Shown { number, .. }) if number.is_some_and(Self::dismiss) => return,
                Some(_) => break,
                None => return,
            }
        }
        if let Some(shown) = self.shown() {
            // It may have ended in the meantime.
            let _ = Tool::new("kill", [shown.asker.to_string()]).run();
        }
    }

    /// Whether the desktop took the card `number` away.
    fn dismiss(number: u32) -> bool {
        let service = "org.freedesktop.Notifications";
        let path = "/org/freedesktop/Notifications";
        let close = ["--user", "call", service, path, service];
        let close = close.into_iter().chain(["CloseNotification", "u"]);
        let number = number.to_string();
        let closed = Tool::new("busctl", close.chain([number.as_str()])).run();
        closed.is_ok()
    }

    /// The card that is waited for, if there is one.
    fn shown(&self) -> Option<Shown> {
        Shown::read(&fs::read_to_string(&self.0).ok()?).filter(Shown::waits)
    }
}

impl Shown {
    fn read(file: &str) -> Option<Self> {
        let mut lines = file.lines();
        Some(Self {
            asker: lines.next()?.parse().ok()?,
            number: lines.next().and_then(|number| number.parse().ok()),
        })
    }

    /// Whether it is still there. Another program may have its number since.
    fn waits(&self) -> bool {
        let name = fs::read_to_string(format!("/proc/{}/comm", self.asker));
        name.is_ok_and(|name| name.trim() == "notify-send")
    }
}

#[cfg(test)]
mod tests;
