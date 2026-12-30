//! The two signatures on a release's `SHA256SUMS`: GPG's, which the installed
//! system's sysupdate checks as well, and the release key's
//! (docs/provisioning/release-key/).
use ed25519_dalek::pkcs8::DecodePublicKey;
use ed25519_dalek::{Signature, VerifyingKey};
use miette::{Result, bail, miette};
use pgp::composed::{Deserializable, DetachedSignature, SignedPublicKey};

use crate::config;

/// The file holding the release key's signature, 64 raw bytes.
pub const NAME: &str = "SHA256SUMS.sig";
pub const MISSING: &str = "the release carries no signature by the LosOS Desktop release key";

/// `SHA256SUMS` and its GPG signature.
pub type Manifest = (Vec<u8>, Vec<u8>);

/// The Ed25519 keys a release may be signed with: one, or two while it is
/// being replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseKeys(Vec<VerifyingKey>);

impl ReleaseKeys {
    /// The keys build.rs compiled in, or `None` in a build without any.
    ///
    /// # Errors
    /// When a key is there that cannot be read.
    pub fn built_in() -> Result<Option<Self>> {
        config::RELEASE_KEYS
            .map(|pem| Self::parse(&String::from_utf8_lossy(pem)))
            .transpose()
    }

    /// The public keys of a PEM file, which holds nothing else.
    ///
    /// # Errors
    /// When a key cannot be read, or there is none.
    pub fn parse(pem: &str) -> Result<Self> {
        const END: &str = "-----END PUBLIC KEY-----";
        let keys = pem
            .split_inclusive(END)
            .map(str::trim)
            .filter(|block| !block.is_empty())
            .map(VerifyingKey::from_public_key_pem)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| miette!("this installer carries a release key it cannot read: {e}"))?;
        if keys.is_empty() {
            bail!("this installer carries an empty release key");
        }
        Ok(Self(keys))
    }

    /// Refuses `sums` unless `signature` is one of these keys' over it.
    ///
    /// # Errors
    /// When it is not, or is no Ed25519 signature.
    pub fn verify(&self, sums: &[u8], signature: &[u8]) -> Result<()> {
        let signature = Signature::from_slice(signature)
            .map_err(|e| miette!("{NAME} is not an Ed25519 signature: {e}"))?;
        if self
            .0
            .iter()
            .any(|key| key.verify_strict(sums, &signature).is_ok())
        {
            return Ok(());
        }
        bail!("the release is not signed with the LosOS Desktop release key");
    }
}

/// Checks a detached signature over `sums` against `keyring`, a binary one
/// that holds the GPG update key.
///
/// # Errors
/// When no key signed it, or the signature or the keyring cannot be read.
pub fn verify_signature(sums: &[u8], signature: &[u8], keyring: &[u8]) -> Result<()> {
    let signature = DetachedSignature::from_bytes(signature)
        .map_err(|e| miette!("SHA256SUMS.gpg is not an OpenPGP signature: {e}"))?;
    let keys = SignedPublicKey::from_bytes_many(keyring)
        .map_err(|e| miette!("the release keyring does not parse: {e}"))?;
    // As systemd-pull does with gpg: any valid key or subkey in the keyring is
    // trusted, since being in it is what trust means here.
    let mut any = false;
    for key in keys {
        let key = key.map_err(|e| miette!("the release keyring does not parse: {e}"))?;
        any = true;
        if key.verify_bindings().is_err() {
            continue;
        }
        if signature.verify(&key, sums).is_ok() {
            return Ok(());
        }
        for subkey in &key.public_subkeys {
            if subkey.verify_bindings(&key).is_ok() && signature.verify(subkey, sums).is_ok() {
                return Ok(());
            }
        }
    }
    if !any {
        bail!("the release keyring holds no key");
    }
    bail!("SHA256SUMS is not signed by the GPG update key");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release::Source;

    // nightly 20261007.102859's manifest and the signature CI made over it,
    // and nixos/keys/update-signing.asc dearmored, as release-options.nix
    // does.
    const KEYRING: &[u8] = include_bytes!("../tests/data/import-pubring.gpg");
    const MANIFEST: &[u8] = include_bytes!("../tests/data/SHA256SUMS");
    const SIGNATURE: &[u8] = include_bytes!("../tests/data/SHA256SUMS.gpg");

    #[test]
    fn accepts_the_release_keys_signature() {
        verify_signature(MANIFEST, SIGNATURE, KEYRING).unwrap();
    }

    #[test]
    fn rejects_a_signature_over_other_bytes() {
        let mut tampered = MANIFEST.to_vec();
        tampered[0] ^= 1;
        assert!(verify_signature(&tampered, SIGNATURE, KEYRING).is_err());
    }

    // Made with the commands docs/provisioning/release-key/ gives, over the
    // same manifest; the private half was thrown away.
    const RELEASE_KEY: &str = "\
-----BEGIN PUBLIC KEY-----
MCowBQYDK2VwAyEAb5qmnblcpyIzE5vUTaLUZpbSUITb87BYawBoTC3bx+U=
-----END PUBLIC KEY-----
";
    const RELEASE_SIGNATURE: &[u8] = include_bytes!("../tests/data/SHA256SUMS.sig");
    // Another key, made the same way.
    const OTHER_KEY: &str = "\
-----BEGIN PUBLIC KEY-----
MCowBQYDK2VwAyEAkHgNZLDV4cWaUSMIVtOGxXPmY4BfJjg9j9m+uJzH02Y=
-----END PUBLIC KEY-----
";

    #[test]
    fn accepts_a_manifest_openssl_signed() {
        let keys = ReleaseKeys::parse(RELEASE_KEY).unwrap();
        keys.verify(MANIFEST, RELEASE_SIGNATURE).unwrap();
        // While the key is replaced, either may have signed.
        let both = ReleaseKeys::parse(&format!("{OTHER_KEY}{RELEASE_KEY}")).unwrap();
        both.verify(MANIFEST, RELEASE_SIGNATURE).unwrap();
    }

    #[test]
    fn refuses_what_the_release_key_did_not_sign() {
        let keys = ReleaseKeys::parse(RELEASE_KEY).unwrap();
        let mut tampered = MANIFEST.to_vec();
        tampered[0] ^= 1;
        assert!(keys.verify(&tampered, RELEASE_SIGNATURE).is_err());
        assert!(keys.verify(MANIFEST, b"").is_err());
        let other = ReleaseKeys::parse(OTHER_KEY).unwrap();
        assert!(other.verify(MANIFEST, RELEASE_SIGNATURE).is_err());
    }

    #[test]
    fn no_manifest_is_read_without_the_release_keys_signature() {
        let keys = ReleaseKeys::parse(RELEASE_KEY).unwrap();
        let dir = std::env::temp_dir().join(format!("losos-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SHA256SUMS"), MANIFEST).unwrap();
        std::fs::write(dir.join("SHA256SUMS.gpg"), SIGNATURE).unwrap();
        let release = Source::Directory(dir.clone());
        let read = |keys| release.manifest_signed_by(&dir, keys);
        assert!(read(None).is_ok());
        assert!(read(Some(&keys)).is_err());
        std::fs::write(dir.join(NAME), RELEASE_SIGNATURE).unwrap();
        assert_eq!(read(Some(&keys)).unwrap().0, MANIFEST);
        let other = ReleaseKeys::parse(OTHER_KEY).unwrap();
        assert!(read(Some(&other)).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_not_a_public_key_is_refused() {
        for pem in ["", "no key", "-----BEGIN PUBLIC KEY-----"] {
            assert!(ReleaseKeys::parse(pem).is_err(), "{pem}");
        }
    }
}
