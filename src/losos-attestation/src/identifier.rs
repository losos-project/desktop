//! The object identifiers a timestamp is made of, and the hashes among them.
use alloc::vec::Vec;

use cms::cert::x509::der::asn1::ObjectIdentifier;
use sha2::{Digest, Sha256, Sha384, Sha512};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Identifier {
    SignedData,
    ContentType,
    MessageDigest,
    TimestampInfo,
    Sha256,
    Sha384,
    Sha512,
}

impl Identifier {
    pub(crate) fn is(self, other: ObjectIdentifier) -> bool {
        ObjectIdentifier::new_unwrap(match self {
            Self::SignedData => "1.2.840.113549.1.7.2",
            Self::ContentType => "1.2.840.113549.1.9.3",
            Self::MessageDigest => "1.2.840.113549.1.9.4",
            Self::TimestampInfo => "1.2.840.113549.1.9.16.1.4",
            Self::Sha256 => "2.16.840.1.101.3.4.2.1",
            Self::Sha384 => "2.16.840.1.101.3.4.2.2",
            Self::Sha512 => "2.16.840.1.101.3.4.2.3",
        }) == other
    }

    /// The hash function `other` names, of those taken here.
    pub(crate) fn named(other: ObjectIdentifier) -> Option<Self> {
        [Self::Sha256, Self::Sha384, Self::Sha512]
            .into_iter()
            .find(|name| name.is(other))
    }

    /// The hash of `bytes`, when this names a hash function.
    pub(crate) fn hash(self, bytes: &[u8]) -> Option<Vec<u8>> {
        match self {
            Self::Sha256 => Some(Sha256::digest(bytes).to_vec()),
            Self::Sha384 => Some(Sha384::digest(bytes).to_vec()),
            Self::Sha512 => Some(Sha512::digest(bytes).to_vec()),
            _ => None,
        }
    }
}
