//! Steps that type, and time what the keys do to the pictures.

use std::thread;
use std::time::{Duration, Instant};

use app_windows_protocol::{modifiers, Key, Message, Text};

use crate::record::arguments::number;
use crate::record::keys::{combo, us_key, MODIFIER_KEYS};
use crate::record::Run;

impl Run {
    fn key(&self, window: u32, code: u32, pressed: bool, mods: u32, text: Option<String>) {
        self.link.send(Message::Key(Key {
            window,
            code,
            pressed,
            modifiers: mods,
            text,
        }));
    }

    /// A key and its modifiers pressed and released in the order hands do.
    fn chord(&self, window: u32, mods: u32, code: u32, text: Option<String>) {
        let held: Vec<u32> = MODIFIER_KEYS
            .iter()
            .filter(|(bit, _)| mods & bit != 0)
            .map(|(_, k)| *k)
            .collect();
        let mut so_far = 0;
        for (bit, code) in MODIFIER_KEYS.iter().filter(|(bit, _)| mods & bit != 0) {
            so_far |= bit;
            self.key(window, *code, true, so_far, None);
        }
        self.key(window, code, true, mods, text);
        self.key(window, code, false, mods, None);
        for code in held.iter().rev() {
            self.key(window, *code, false, 0, None);
        }
        // CGEvent posts are not queued behind each other's handling; a
        // moment between keys keeps them in order in the app.
        thread::sleep(Duration::from_millis(15));
    }

    pub(super) fn type_keys(&self, rest: &str) -> Result<(), String> {
        let window = self.current()?.window;
        for c in rest.chars() {
            let (code, shift) =
                us_key(c).ok_or_else(|| format!("no key on a US keyboard types {c:?}"))?;
            self.chord(
                window,
                if shift { modifiers::SHIFT } else { 0 },
                code,
                Some(c.to_string()),
            );
        }
        Ok(())
    }

    pub(super) fn type_text(&self, rest: &str) -> Result<(), String> {
        let window = self.current()?.window;
        self.link.send(Message::Text(Text {
            window,
            text: rest.to_owned(),
        }));
        Ok(())
    }

    pub(super) fn press(&self, rest: &str) -> Result<(), String> {
        let window = self.current()?.window;
        let (mods, code) = combo(rest.trim())?;
        self.chord(window, mods, code, None);
        Ok(())
    }

    pub(super) fn hold(&mut self, args: &[&str]) -> Result<(), String> {
        let window = self.current()?.window;
        let (mods, code) = combo(args.first().ok_or("which key?")?)?;
        let length = Duration::from_millis(number(args.get(1).copied())?);
        let before = self.pictures(window);
        let started = Instant::now();
        // What a host's own key repeat does: the press again and
        // again, 30 times a second, until the release.
        while started.elapsed() < length {
            self.key(window, code, true, mods, None);
            self.pump(Duration::from_millis(33), |_| false);
        }
        self.key(window, code, false, mods, None);
        self.pump(Duration::from_millis(300), |_| false);
        self.last_hold = Some((self.pictures(window) - before, started.elapsed()));
        Ok(())
    }

    pub(super) fn expect_rate(&self, args: &[&str]) -> Result<(), String> {
        let wanted: f64 = number(args.first().copied())?;
        let (pictures, took) = self.last_hold.ok_or("no `hold` to measure")?;
        let counted = f64::from(u32::try_from(pictures).unwrap_or(u32::MAX));
        let rate = counted / took.as_secs_f64();
        eprintln!(
            "          {pictures} pictures in {:.2} s: {rate:.1} a second",
            took.as_secs_f64()
        );
        if rate < wanted {
            return Err(format!("{rate:.1} pictures a second, wanted {wanted}"));
        }
        Ok(())
    }

    pub(super) fn time_keys(&mut self, args: &[&str]) -> Result<(), String> {
        let window = self.current()?.window;
        let times: usize = number(args.first().copied())?;
        for _ in 0..times {
            // Settle, so the picture waited for is this key's.
            self.pump(Duration::from_millis(250), |_| false);
            let before = self.pictures(window);
            let sent = Instant::now();
            self.chord(window, 0, 57, Some(" ".into()));
            if self.pump(Duration::from_secs(2), |w| {
                w.pictures.get(&window).is_some_and(|s| s.count > before)
            }) {
                self.latencies.push(sent.elapsed().as_secs_f64() * 1000.0);
            }
        }
        if self.latencies.is_empty() {
            return Err("no key showed in a picture".into());
        }
        Ok(())
    }
}
