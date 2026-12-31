use std::{cell::RefCell, fs};

use blind_rsa_signatures::{BlindMessage, DefaultRng, KeyPairSha384PSSRandomized as KeyPair};
use miette::{Result, bail};
use tempfile::TempDir;
use time::{Date, Duration, Month};

use super::Tokens;
use crate::{Key, Service};

/// A service that notes what it was asked, and may be down.
struct Fake {
    pair: KeyPair,
    asked: RefCell<Vec<String>>,
    down: RefCell<bool>,
}

impl Fake {
    fn note(&self, what: &str) -> Result<()> {
        if *self.down.borrow() {
            bail!("down");
        }
        self.asked.borrow_mut().push(what.to_owned());
        Ok(())
    }
}

impl Service for Fake {
    fn sign(&self, blinded: &[u8]) -> Result<Vec<u8>> {
        self.note("sign")?;
        let numbers = blinded.chunks(256).map(|one| BlindMessage(one.to_vec()));
        let signatures = numbers.map(|one| self.pair.sk.blind_sign(&one).expect("a signature").0);
        Ok(signatures.flatten().collect())
    }

    fn ping(&self, token: &str) -> Result<Vec<u8>> {
        self.note(&token[..10])?;
        Ok(b"PONG".to_vec())
    }
}

/// A computer in 2026, with what it needs to be counted.
struct Computer {
    home: TempDir,
    key: Key,
    service: Fake,
}

impl Computer {
    fn new() -> Self {
        let pair = KeyPair::generate(&mut DefaultRng, 2048).expect("a key");
        Self {
            home: TempDir::new().expect("a folder"),
            key: Key::parse(&pair.pk.to_pem().expect("a PEM")).expect("the same key"),
            service: Fake {
                pair,
                asked: RefCell::default(),
                down: RefCell::new(false),
            },
        }
    }

    fn tokens(&self) -> Tokens {
        Tokens::new(self.home.path().join("losos/ping-tokens"))
    }

    /// One run on the `day`th day from 1 December, and what it asked.
    fn step(&self, day: i64) -> Result<Vec<String>> {
        let first = Date::from_calendar_date(2026, Month::December, 1).expect("a date");
        let today = first + Duration::days(day);
        self.tokens().step(today, &self.key, &self.service)?;
        Ok(self.service.asked.take())
    }
}

#[test]
fn a_day_has_one_ping_and_a_run_asks_one_thing() {
    let computer = Computer::new();
    assert_eq!(computer.step(0).expect("tokens"), ["sign"]);
    assert_eq!(computer.step(0).expect("nothing"), [""; 0]);
    assert_eq!(computer.step(1).expect("a ping"), ["2026-12-02"]);
    assert_eq!(computer.step(1).expect("nothing"), [""; 0]);
    // On the sixth day the first run pings and the second gets tokens.
    assert_eq!(computer.step(5).expect("a ping"), ["2026-12-06"]);
    assert_eq!(computer.step(5).expect("tokens"), ["sign"]);
    // After a long time off, all tokens are of days gone by.
    assert_eq!(computer.step(100).expect("tokens"), ["sign"]);
}

#[test]
fn a_ping_that_failed_is_sent_later() {
    let computer = Computer::new();
    computer.step(0).expect("tokens");
    computer.service.down.replace(true);
    assert!(computer.step(1).is_err());
    computer.service.down.replace(false);
    assert_eq!(computer.step(1).expect("a ping"), ["2026-12-02"]);
}

#[test]
fn turning_it_off_deletes_the_tokens() {
    let computer = Computer::new();
    computer.tokens().clear().expect("nothing to delete");
    computer.step(0).expect("tokens");
    computer.tokens().clear().expect("deleted");
    let left = fs::read_dir(computer.home.path().join("losos")).expect("a folder");
    assert_eq!(left.count(), 0);
}
