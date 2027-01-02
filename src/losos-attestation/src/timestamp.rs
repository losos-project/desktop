//! When an attestation was signed, by a time-stamp authority's word (RFC
//! 3161). The signer's certificate lasts months, so a release is checked at
//! this time and not by this machine's clock.
use alloc::vec::Vec;

use cms::cert::x509::attr::Attributes;
use cms::cert::x509::der::asn1::{GeneralizedTime, ObjectIdentifier, OctetString};
use cms::cert::x509::der::{Any, Decode, Encode, Error};
use cms::content_info::ContentInfo;
use cms::signed_data::{SignedData, SignerInfo};
use rustls_pki_types::UnixTime;

use crate::certificates::Certificates;
use crate::identifier::Identifier;
use crate::purpose::Purpose;
use crate::refusal::Refusal;

/// What the authority signed: that it saw a message with this hash then.
#[derive(Debug)]
pub(crate) struct Timestamp {
    message: Vec<u8>,
    time: UnixTime,
    /// The bytes the authority's signature is over, and that signature.
    signed: Vec<u8>,
    signature: Vec<u8>,
}

impl Timestamp {
    /// Reads a `TimeStampResp`, whose parts must agree with each other.
    pub(crate) fn parse(answer: &[u8]) -> Result<Self, Refusal> {
        Self::read(answer)
            .ok()
            .flatten()
            .ok_or(Refusal::Unreadable("timestamp"))
    }

    /// The time, when the authority has a certificate for that by a pinned
    /// root and signed it for `message`.
    pub(crate) fn of(
        &self,
        message: &[u8],
        certificates: &Certificates,
    ) -> Result<UnixTime, Refusal> {
        let vouched = Identifier::Sha256.hash(message) == Some(self.message.clone())
            && certificates.others().iter().any(|authority| {
                certificates.signed(
                    authority,
                    Purpose::TimeStamping,
                    self.time,
                    &self.signed,
                    &self.signature,
                )
            });
        vouched.then_some(self.time).ok_or(Refusal::Time)
    }

    fn read(answer: &[u8]) -> Result<Option<Self>, Error> {
        // TimeStampResp is a status and the token, which a refusal lacks.
        let answer = Vec::<Any>::from_der(answer)?;
        let Some(token) = answer.get(1) else {
            return Ok(None);
        };
        let token = ContentInfo::from_der(&token.to_der()?)?;
        if !Identifier::SignedData.is(token.content_type) {
            return Ok(None);
        }
        let data = SignedData::from_der(&token.content.to_der()?)?;
        let content = data.encap_content_info;
        let ([signer], Some(info)) = (data.signer_infos.0.as_slice(), content.econtent) else {
            return Ok(None);
        };
        if !Identifier::TimestampInfo.is(content.econtent_type) {
            return Ok(None);
        }
        Self::from_info(info.value(), signer)
    }

    /// From a `TSTInfo`: version, policy, imprint, serial number, time and
    /// what may follow.
    fn from_info(info: &[u8], authority: &SignerInfo) -> Result<Option<Self>, Error> {
        let fields = Vec::<Any>::from_der(info)?;
        let [_, _, imprint, _, time, ..] = fields.as_slice() else {
            return Ok(None);
        };
        let imprint = imprint.decode_as::<Vec<Any>>()?;
        let ([algorithm, hash], Some(attributes)) = (imprint.as_slice(), &authority.signed_attrs)
        else {
            return Ok(None);
        };
        let algorithm = algorithm.decode_as::<Vec<Any>>()?;
        let hashed_with = match algorithm.first() {
            Some(name) => name.decode_as::<ObjectIdentifier>()?,
            None => return Ok(None),
        };
        if !Identifier::Sha256.is(hashed_with) || !Self::agrees(attributes, info, authority)? {
            return Ok(None);
        }
        let time = time.decode_as::<GeneralizedTime>()?;
        Ok(Some(Self {
            message: hash.decode_as::<OctetString>()?.into_bytes(),
            time: UnixTime::since_unix_epoch(time.to_unix_duration()),
            signed: attributes.to_der()?,
            signature: authority.signature.as_bytes().to_vec(),
        }))
    }

    /// Whether the signed attributes are about `info`: its type and its hash.
    fn agrees(attributes: &Attributes, info: &[u8], authority: &SignerInfo) -> Result<bool, Error> {
        let one = |wanted: Identifier| {
            let mut found = attributes.iter().filter(|field| wanted.is(field.oid));
            match (found.next(), found.next()) {
                (Some(field), None) if field.values.len() == 1 => field.values.get(0),
                _ => None,
            }
        };
        let (Some(kind), Some(hash)) =
            (one(Identifier::ContentType), one(Identifier::MessageDigest))
        else {
            return Ok(false);
        };
        let hash = hash.decode_as::<OctetString>()?;
        let expected = Identifier::named(authority.digest_alg.oid).and_then(|name| name.hash(info));
        Ok(Identifier::TimestampInfo.is(kind.decode_as()?)
            && expected.is_some_and(|expected| expected == hash.as_bytes()))
    }
}
