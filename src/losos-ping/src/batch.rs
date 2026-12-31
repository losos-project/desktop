//! Tokens on their way: what the service signs, and what becomes of it.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use blind_rsa_signatures::{
    BlindSignature, BlindingResult, DefaultRng, PublicKeySha384PSSRandomized as PublicKey,
};
use miette::{IntoDiagnostic, Result, ensure, miette};
use time::{Date, Duration};

/// The service's public key. It is in the image, so the service cannot give
/// one computer a key of its own to know it by.
pub struct Key(PublicKey);

impl Key {
    /// The key in a PEM file's text.
    ///
    /// # Errors
    /// When it is none.
    pub fn parse(pem: &str) -> Result<Self> {
        PublicKey::from_pem(pem).map(Self).into_diagnostic()
    }
}

/// One token of a batch, with what only this computer knows of it.
struct Pending {
    day: Date,
    blinding: BlindingResult,
}

/// A token for each of the next days.
pub struct Batch<'a> {
    key: &'a Key,
    pending: Vec<Pending>,
}

impl<'a> Batch<'a> {
    /// Tokens for the days after `today`: always eight, so that their number
    /// says nothing about how many are left here.
    ///
    /// # Errors
    /// When the key cannot blind.
    pub fn after(today: Date, key: &'a Key) -> Result<Self> {
        let pending = (1..=8).map(|days| {
            let day = today + Duration::days(days);
            let blinding = key
                .0
                .blind(&mut DefaultRng, Self::message(day))
                .into_diagnostic()?;
            Ok(Pending { day, blinding })
        });
        Ok(Self {
            key,
            pending: pending.collect::<Result<_>>()?,
        })
    }

    fn message(day: Date) -> String {
        format!("losos-ping {day}")
    }

    /// What the service gets to see: a random number for each token.
    #[must_use]
    pub fn blinded(&self) -> Vec<u8> {
        let numbers = self.pending.iter().map(|one| &one.blinding.blind_message.0);
        numbers.flatten().copied().collect()
    }

    /// Each day's token, from the service's answer. Every signature is checked
    /// against the key.
    ///
    /// # Errors
    /// When one is not the key's.
    pub fn signed(self, answer: &[u8]) -> Result<Vec<(Date, String)>> {
        let size = answer.len() / self.pending.len();
        ensure!(
            size > 0 && answer.len() == size * self.pending.len(),
            "the service did not sign every token"
        );
        let signatures = answer.chunks(size);
        let tokens = self.pending.iter().zip(signatures).map(|(one, bytes)| {
            let blind = BlindSignature(bytes.to_vec());
            let message = Self::message(one.day);
            let signature = self
                .key
                .0
                .finalize(&blind, &one.blinding, message)
                .into_diagnostic()?;
            let randomizer = one
                .blinding
                .msg_randomizer
                .ok_or_else(|| miette!("a token without its random part"))?;
            let [randomizer, signature] =
                [&randomizer.0[..], &signature.0].map(|part| URL_SAFE_NO_PAD.encode(part));
            Ok((one.day, format!("{}.{randomizer}.{signature}", one.day)))
        });
        tokens.collect()
    }
}

#[cfg(test)]
mod tests;
