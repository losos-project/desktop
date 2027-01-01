//! What Avahi calls the questions it does not answer.

use zbus::names::ErrorName;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("these are not the arguments")]
    Arguments,
    #[error("only the local network is asked")]
    Domain,
    #[error("this object is not there, or somebody else's")]
    Object,
    #[error("nobody on the network answered")]
    Silence,
    #[error("only printers and other services are looked for here")]
    Support,
    #[error("one program has too many questions open")]
    TooMany,
    #[error("a kind of service is written like _ipp._tcp")]
    Type,
}

impl Refusal {
    /// Its name on the bus, by which Avahi's library knows it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Arguments => "org.freedesktop.Avahi.InvalidArgumentError",
            Self::Domain => "org.freedesktop.Avahi.InvalidDomainNameError",
            Self::Object => "org.freedesktop.Avahi.InvalidObjectError",
            Self::Silence => "org.freedesktop.Avahi.TimeoutError",
            Self::Support => "org.freedesktop.Avahi.NotSupportedError",
            Self::TooMany => "org.freedesktop.Avahi.TooManyObjectsError",
            Self::Type => "org.freedesktop.Avahi.InvalidServiceTypeError",
        }
    }
}

impl From<Refusal> for ErrorName<'static> {
    fn from(refusal: Refusal) -> Self {
        Self::from_static_str_unchecked(refusal.name())
    }
}
