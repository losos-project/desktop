//! Chrome's `.crx`: a zip behind a header that says who signed it. The
//! header (`CrxFileHeader`, a protobuf message) holds a proof, a public key
//! and its signature, for every signer under field 2 (RSA) or 3 (ECDSA), and
//! under 10000 the signed data, which names the extension's id. The id is
//! the start of its own key's SHA-256; the store signs too, with its key.
//!
//! An id is worth only the signature behind it: it decides which installed
//! extension a package replaces and whose stored data it reads. So every
//! proof has to verify over the whole package, as Chrome requires, and one
//! of them has to be the id's own.

use ring::signature::{self, UnparsedPublicKey, VerificationAlgorithm};
use sha2::{Digest, Sha256};
use spki::der::Decode as _;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("it is cut off or malformed")]
    Malformed,
    #[error("it is a version {0} .crx, and only version 3 has a signature that counts")]
    Version(u32),
    #[error("a signature does not match what it holds, so it was changed after it was signed")]
    Signature,
    #[error("it is not signed with the key its id comes from")]
    Identity,
}

/// A package whose signatures all hold.
#[derive(Debug)]
pub struct Signed<'a> {
    pub zip: &'a [u8],
    /// The key the extension's id comes from, as the header holds it.
    pub key: &'a [u8],
}

/// What a proof is made with, by its field in the header.
#[derive(Clone, Copy, Debug)]
enum Scheme {
    Rsa,
    Ecdsa,
}

impl Scheme {
    fn of(field: u64) -> Option<Self> {
        match field {
            2 => Some(Scheme::Rsa),
            3 => Some(Scheme::Ecdsa),
            _ => None,
        }
    }

    fn algorithm(self) -> &'static dyn VerificationAlgorithm {
        match self {
            // Extensions from before 2012 have 1024-bit keys, and cannot
            // change them without changing their id.
            Scheme::Rsa => &signature::RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY,
            Scheme::Ecdsa => &signature::ECDSA_P256_SHA256_ASN1,
        }
    }
}

/// One signer's key, with its signature over the package.
struct Proof<'a> {
    scheme: Scheme,
    key: &'a [u8],
    signature: &'a [u8],
}

impl<'a> Proof<'a> {
    fn read((field, message): (u64, &'a [u8])) -> Option<Result<Self, Error>> {
        let scheme = Scheme::of(field)?;
        let fields = Fields(message);
        let proof = fields.get(1).zip(fields.get(2));
        Some(proof.ok_or(Error::Malformed).map(|(key, signature)| Proof {
            scheme,
            key,
            signature,
        }))
    }

    fn verify(&self, message: &[u8]) -> Result<(), Error> {
        let info =
            spki::SubjectPublicKeyInfoRef::from_der(self.key).map_err(|_| Error::Malformed)?;
        let key = info.subject_public_key.as_bytes().ok_or(Error::Malformed)?;
        UnparsedPublicKey::new(self.scheme.algorithm(), key)
            .verify(message, self.signature)
            .map_err(|_| Error::Signature)
    }
}

impl<'a> Signed<'a> {
    /// Whether `bytes` are a `.crx` at all.
    #[must_use]
    pub fn is_crx(bytes: &[u8]) -> bool {
        bytes.starts_with(b"Cr24")
    }

    /// The package in `bytes`, once every signature on it holds.
    ///
    /// # Errors
    /// When it is cut off, of another version, not signed by the key its id
    /// comes from, or changed after it was signed.
    pub fn verify(bytes: &'a [u8]) -> Result<Self, Error> {
        let number = |at: usize| {
            let four = bytes.get(at..at + 4)?;
            Some(u32::from_le_bytes(four.try_into().ok()?))
        };
        match number(4).ok_or(Error::Malformed)? {
            3 => {}
            other => return Err(Error::Version(other)),
        }
        let length = number(8).and_then(|n| usize::try_from(n).ok());
        let (header, zip) = length
            .and_then(|n| bytes[12..].split_at_checked(n))
            .ok_or(Error::Malformed)?;
        let header = Fields(header);
        let data = header.get(10000).ok_or(Error::Malformed)?;
        let id = Fields(data).get(1).ok_or(Error::Malformed)?;
        let proofs = header
            .iter()
            .filter_map(Proof::read)
            .collect::<Result<Vec<_>, _>>()?;
        let own = proofs
            .iter()
            .find(|proof| id.len() == 16 && Sha256::digest(proof.key).starts_with(id))
            .ok_or(Error::Identity)?;
        let message = Self::message(data, zip)?;
        proofs.iter().try_for_each(|proof| proof.verify(&message))?;
        Ok(Signed { zip, key: own.key })
    }

    /// The bytes every signer signs.
    fn message(data: &[u8], zip: &[u8]) -> Result<Vec<u8>, Error> {
        let length = u32::try_from(data.len()).map_err(|_| Error::Malformed)?;
        Ok([
            b"CRX3 SignedData\x00",
            length.to_le_bytes().as_slice(),
            data,
            zip,
        ]
        .concat())
    }
}

/// The length-delimited fields of a protobuf message, as (number, bytes);
/// varints are skipped and anything malformed ends the list. A CRX header
/// needs no more of protobuf than this.
#[derive(Clone, Copy)]
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn iter(self) -> impl Iterator<Item = (u64, &'a [u8])> {
        let mut rest = self;
        std::iter::from_fn(move || rest.next_field())
    }

    fn get(self, number: u64) -> Option<&'a [u8]> {
        self.iter()
            .find(|(n, _)| *n == number)
            .map(|(_, value)| value)
    }

    fn next_field(&mut self) -> Option<(u64, &'a [u8])> {
        loop {
            let tag = self.varint()?;
            match tag & 7 {
                0 => {
                    self.varint()?;
                }
                2 => {
                    let length = usize::try_from(self.varint()?).ok()?;
                    let (value, rest) = self.0.split_at_checked(length)?;
                    self.0 = rest;
                    return Some((tag >> 3, value));
                }
                _ => return None,
            }
        }
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.0.split_first()?;
            self.0 = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
}

#[cfg(test)]
pub mod tests;
