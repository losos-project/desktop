//! The calls that are answered, as Avahi's library and GTK make them.

use zbus::{Message, message::Type};

use crate::{
    error::Refusal,
    question::{Kind, Reach},
};

/// One service, and which address of it is wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sought {
    name: String,
    kind: Kind,
    reach: Reach,
    /// As resolved takes it: 0 for any, 2 for IPv4, 10 for IPv6.
    family: i32,
}

impl Sought {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn kind(&self) -> &Kind {
        &self.kind
    }

    /// Card, name, kind, domain, family and flags, for resolved.
    pub fn question(&self) -> (i32, &str, &str, &str, i32, u64) {
        let (card, flags) = (self.reach.card(), self.reach.flags());
        let kind = self.kind.as_str();
        (card, &self.name, kind, "local", self.family, flags)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Ping,
    Version,
    ApiVersion,
    State,
    /// Who has services of a kind.
    Browse(Kind, Reach),
    /// What there is to a name, of one of DNS's kinds.
    Records(String, u16, Reach),
    /// Where a service is, told by an object or at once.
    Resolver(Sought),
    Resolve(Sought),
    Start,
    Free,
}

impl Call {
    /// What `message` asks for, or nothing if it is no call.
    pub fn read(message: &Message) -> Option<Result<Self, Refusal>> {
        let header = message.header();
        if header.message_type() != Type::MethodCall {
            return None;
        }
        Some(match header.member()?.as_str() {
            "Ping" => Ok(Self::Ping),
            "GetVersionString" => Ok(Self::Version),
            "GetAPIVersion" => Ok(Self::ApiVersion),
            "GetState" => Ok(Self::State),
            "ServiceBrowserNew" => Self::browse(message),
            "RecordBrowserNew" => Self::records(message),
            "ServiceResolverNew" => Self::sought(message).map(Self::Resolver),
            "ResolveService" => Self::sought(message).map(Self::Resolve),
            "Start" => Ok(Self::Start),
            "Free" => Ok(Self::Free),
            _ => Err(Refusal::Support),
        })
    }

    fn browse(message: &Message) -> Result<Self, Refusal> {
        let (card, protocol, kind, domain, _): (i32, i32, String, String, u32) =
            Self::arguments(message)?;
        Ok(Self::Browse(
            Kind::new(&kind, &domain)?,
            Reach::new(card, protocol),
        ))
    }

    fn records(message: &Message) -> Result<Self, Refusal> {
        let (card, protocol, name, _, number, _): (i32, i32, String, u16, u16, u32) =
            Self::arguments(message)?;
        let domain = name.trim_end_matches('.').rsplit('.').next();
        if domain != Some("local") {
            return Err(Refusal::Domain);
        }
        Ok(Self::Records(name, number, Reach::new(card, protocol)))
    }

    fn sought(message: &Message) -> Result<Sought, Refusal> {
        type Arguments = (i32, i32, String, String, String, i32, u32);
        let (card, protocol, name, kind, domain, address, _): Arguments = Self::arguments(message)?;
        Ok(Sought {
            name,
            kind: Kind::new(&kind, &domain)?,
            reach: Reach::new(card, protocol),
            family: match address {
                0 => 2,
                1 => 10,
                _ => 0,
            },
        })
    }

    fn arguments<Value>(message: &Message) -> Result<Value, Refusal>
    where
        Value: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        message.body().deserialize().map_err(|_| Refusal::Arguments)
    }
}
