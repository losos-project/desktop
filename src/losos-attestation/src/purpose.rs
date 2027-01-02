//! What a certificate may be used for.
use cms::cert::x509::Certificate;
use cms::cert::x509::der::Decode;
use cms::cert::x509::ext::pkix::ExtendedKeyUsage;
use webpki::KeyUsage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    CodeSigning,
    TimeStamping,
}

impl Purpose {
    /// For a whole chain. GitHub's certificates in between name no purpose,
    /// so only one that names others is refused.
    pub(crate) fn usage(self) -> KeyUsage {
        KeyUsage::required_if_present(self.identifier())
    }

    /// Whether `certificate` itself says that it is for this.
    pub(crate) fn is_of(self, certificate: &[u8]) -> bool {
        let uses = Certificate::from_der(certificate)
            .and_then(|read| read.tbs_certificate.get::<ExtendedKeyUsage>());
        uses.is_ok_and(|uses| {
            uses.is_some_and(|(_, uses)| {
                uses.0.iter().any(|one| one.as_bytes() == self.identifier())
            })
        })
    }

    /// 1.3.6.1.5.5.7.3.3 and .8, as DER writes them.
    fn identifier(self) -> &'static [u8] {
        match self {
            Self::CodeSigning => &[0x2b, 6, 1, 5, 5, 7, 3, 3],
            Self::TimeStamping => &[0x2b, 6, 1, 5, 5, 7, 3, 8],
        }
    }
}
