//! How far Tor has got with connecting, as it tells whoever asks on its
//! control socket (Tor's control-spec, `GETINFO status/bootstrap-phase`).

use std::{
    fmt::{self, Display, Formatter},
    io::{self, Read, Write},
};

/// The last step Tor took, and what keeps it from the next one.
///
/// Tor names the relay it could not reach too. That is left out: which relays
/// a gateway uses is nobody's business outside it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bootstrap<'a> {
    percent: u8,
    step: &'a str,
    problem: Option<&'a str>,
}

impl<'a> Bootstrap<'a> {
    /// Asks Tor at the other end of `control` and gives its whole answer,
    /// which ends when Tor hangs up.
    ///
    /// # Errors
    /// The socket fails, or Tor does not answer in time.
    pub fn ask(mut control: impl Read + Write) -> io::Result<String> {
        control.write_all(b"AUTHENTICATE\r\nGETINFO status/bootstrap-phase\r\nQUIT\r\n")?;
        let mut answer = String::new();
        control.read_to_string(&mut answer)?;
        Ok(answer)
    }

    /// The step in Tor's `answer`; none when it did not say.
    #[must_use]
    pub fn read(answer: &'a str) -> Option<Self> {
        let said = answer
            .lines()
            .find_map(|line| line.split_once("status/bootstrap-phase="))?
            .1;
        // What is quoted is for people, and may hold anything.
        let words = || said.split('"').step_by(2).flat_map(str::split_whitespace);
        let value = |name: &str| {
            words()
                .filter_map(|word| word.split_once('='))
                .find_map(|(key, value)| (key == name).then_some(value))
        };
        Some(Self {
            percent: value("PROGRESS")?.parse().ok()?,
            step: value("TAG")?,
            problem: value("REASON").filter(|_| words().next() == Some("WARN")),
        })
    }
}

impl Display for Bootstrap<'_> {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        writeln!(out, "tor-progress={}", self.percent)?;
        writeln!(out, "tor-step={}", self.step)?;
        self.problem
            .map_or(Ok(()), |problem| writeln!(out, "tor-problem={problem}"))
    }
}
