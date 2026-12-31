use blind_rsa_signatures::{BlindMessage, DefaultRng, KeyPairSha384PSSRandomized as KeyPair};
use time::{Date, Month};

use super::{Batch, Key};

/// A service with a key, as proxy/ signs.
struct Signer(KeyPair);

impl Signer {
    fn new() -> Self {
        Self(KeyPair::generate(&mut DefaultRng, 2048).expect("a key"))
    }

    fn key(&self) -> Key {
        Key::parse(&self.0.pk.to_pem().expect("a PEM")).expect("the same key")
    }

    fn sign(&self, blinded: &[u8]) -> Vec<u8> {
        let numbers = blinded.chunks(256).map(|one| BlindMessage(one.to_vec()));
        let signatures = numbers.map(|one| self.0.sk.blind_sign(&one).expect("a signature").0);
        signatures.flatten().collect()
    }
}

fn new_year() -> Date {
    Date::from_calendar_date(2026, Month::December, 31).expect("a date")
}

#[test]
fn a_batch_becomes_a_token_for_each_of_the_next_days() {
    let signer = Signer::new();
    let key = signer.key();
    let batch = Batch::after(new_year(), &key).expect("a batch");
    let blinded = batch.blinded();
    assert_eq!(blinded.len(), 8 * 256);
    let tokens = batch.signed(&signer.sign(&blinded)).expect("tokens");
    assert_eq!(tokens.len(), 8);
    let (day, token) = &tokens[0];
    assert_eq!(day.to_string(), "2027-01-01");
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts[0], "2027-01-01");
    assert_eq!((parts[1].len(), parts[2].len()), (43, 342));
}

#[test]
fn another_answer_is_noticed() {
    let signer = Signer::new();
    let key = signer.key();
    for size in [0, 1, 7 * 256, 8 * 256] {
        let batch = Batch::after(new_year(), &key).expect("a batch");
        assert!(batch.signed(&vec![1; size]).is_err(), "{size}");
    }
}
