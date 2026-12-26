use super::*;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair as _, ECDSA_P256_SHA256_ASN1_SIGNING};

/// Someone who signs packages.
pub struct Signer {
    pair: EcdsaKeyPair,
}

impl Signer {
    /// What comes before a P-256 point in its `SubjectPublicKeyInfo`.
    const PREFIX: [u8; 26] = [
        0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08,
        0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
    ];

    pub(crate) fn new() -> Self {
        let (random, algorithm) = (SystemRandom::new(), &ECDSA_P256_SHA256_ASN1_SIGNING);
        let document = EcdsaKeyPair::generate_pkcs8(algorithm, &random).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(algorithm, document.as_ref(), &random).unwrap();
        Signer { pair }
    }

    #[must_use]
    pub fn key(&self) -> Vec<u8> {
        [&Self::PREFIX, self.pair.public_key().as_ref()].concat()
    }

    /// The id's bytes for this signer's key.
    #[must_use]
    pub fn id(&self) -> Vec<u8> {
        Sha256::digest(self.key())[..16].to_vec()
    }

    fn proof(&self, message: &[u8]) -> Vec<u8> {
        let signature = self.pair.sign(&SystemRandom::new(), message).unwrap();
        field(
            3,
            &[field(1, &self.key()), field(2, signature.as_ref())].concat(),
        )
    }

    /// `zip` as this signer's package.
    #[must_use]
    pub fn package(&self, zip: &[u8]) -> Vec<u8> {
        package(&self.id(), &[self], zip)
    }
}

/// `zip` under `id`, signed by every one of `signers`.
fn package(id: &[u8], signers: &[&Signer], zip: &[u8]) -> Vec<u8> {
    let data = field(1, id);
    let message = Signed::message(&data, zip).unwrap();
    let mut header: Vec<u8> = signers
        .iter()
        .flat_map(|signer| signer.proof(&message))
        .collect();
    header.extend(field(10000, &data));
    let length = u32::try_from(header.len()).unwrap().to_le_bytes();
    [b"Cr24\x03\x00\x00\x00", length.as_slice(), &header, zip].concat()
}

/// A protobuf length-delimited field.
fn field(number: u64, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for mut n in [number << 3 | 2, value.len() as u64] {
        while n >= 0x80 {
            out.push(n.to_le_bytes()[0] | 0x80);
            n >>= 7;
        }
        out.push(n.to_le_bytes()[0]);
    }
    out.extend_from_slice(value);
    out
}

#[test]
fn a_package_its_signers_made_verifies() {
    let (store, own) = (Signer::new(), Signer::new());
    let bytes = package(&own.id(), &[&store, &own], b"PK the zip");
    let signed = Signed::verify(&bytes).unwrap();
    assert_eq!(
        (signed.zip, signed.key),
        (b"PK the zip".as_slice(), own.key().as_slice())
    );
}

#[test]
fn a_changed_package_does_not() {
    let signer = Signer::new();
    let mut bytes = signer.package(b"PK the zip");
    *bytes.last_mut().unwrap() ^= 1;
    assert_eq!(Signed::verify(&bytes).unwrap_err(), Error::Signature);
}

#[test]
fn an_id_takes_its_own_key() {
    let (victim, attacker) = (Signer::new(), Signer::new());
    // Another's id, signed only by oneself.
    let bytes = package(&victim.id(), &[&attacker], b"PK");
    assert_eq!(Signed::verify(&bytes).unwrap_err(), Error::Identity);
    // An id every key would match.
    let bytes = package(b"", &[&attacker], b"PK");
    assert_eq!(Signed::verify(&bytes).unwrap_err(), Error::Identity);
    // The victim's key, with a signature that is not theirs.
    let message = Signed::message(&field(1, &victim.id()), b"PK").unwrap();
    let stolen = attacker.pair.sign(&SystemRandom::new(), &message).unwrap();
    let proof = field(
        3,
        &[field(1, &victim.key()), field(2, stolen.as_ref())].concat(),
    );
    let header = [proof, field(10000, &field(1, &victim.id()))].concat();
    let length = u32::try_from(header.len()).unwrap().to_le_bytes();
    let bytes = [b"Cr24\x03\x00\x00\x00", length.as_slice(), &header, b"PK"].concat();
    assert_eq!(Signed::verify(&bytes).unwrap_err(), Error::Signature);
}

#[test]
fn anything_else_is_refused() {
    assert_eq!(
        Signed::verify(b"Cr24\x02\x00\x00\x00").unwrap_err(),
        Error::Version(2)
    );
    assert_eq!(Signed::verify(b"Cr24").unwrap_err(), Error::Malformed);
    assert_eq!(
        Signed::verify(b"Cr24\x03\x00\x00\x00\xff\xff\xff\xffPK").unwrap_err(),
        Error::Malformed
    );
}

/// The store's own RSA and ECDSA signatures, on a package fetched by hand.
#[test]
#[ignore = "needs DANUBE_CRX, the path of a .crx from the Chrome Web Store"]
fn a_store_package_verifies() {
    let bytes = std::fs::read(std::env::var("DANUBE_CRX").unwrap()).unwrap();
    assert!(Signed::verify(&bytes).unwrap().zip.starts_with(b"PK"));
}
