//! A D-Bus message's body as it travels, and what a portal's reply holds.

use std::collections::HashMap;
use std::hash::BuildHasher;

use zvariant::{OwnedValue, Structure, Value};

/// A message body, the way it travels: its signature, without the
/// parentheses round the whole, and its bytes in D-Bus's little-endian
/// encoding.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub signature: String,
    pub bytes: Vec<u8>,
}

fn context() -> zvariant::serialized::Context {
    zvariant::serialized::Context::new_dbus(zvariant::LE, 0)
}

impl Body {
    /// A message's body, in whatever byte order it came.
    ///
    /// # Errors
    /// If it does not read as its signature says.
    pub fn of(message: &zbus::Message) -> zbus::Result<Body> {
        let body = message.body();
        if body.is_empty() {
            return Ok(Body::empty());
        }
        let fields: Structure = body.deserialize()?;
        Body::from_fields(fields.into_fields())
    }

    #[must_use]
    pub fn empty() -> Body {
        Body {
            signature: String::new(),
            bytes: Vec::new(),
        }
    }

    /// The body holding `fields`, in order.
    ///
    /// # Errors
    /// If they cannot be written as one D-Bus structure.
    pub fn from_fields(fields: Vec<Value<'_>>) -> zbus::Result<Body> {
        if fields.is_empty() {
            return Ok(Body::empty());
        }
        let mut builder = zvariant::StructureBuilder::new();
        for field in fields {
            builder = builder.append_field(field);
        }
        let structure = builder.build()?;
        let signature = structure.signature().to_string_no_parens();
        let bytes = zvariant::to_bytes(context(), &structure)?.to_vec();
        Ok(Body { signature, bytes })
    }

    /// Its fields, in order.
    ///
    /// # Errors
    /// If its bytes do not read as its signature says.
    pub fn fields(&self) -> zbus::Result<Vec<OwnedValue>> {
        if self.signature.is_empty() {
            return Ok(Vec::new());
        }
        let signature = zvariant::Signature::try_from(format!("({})", self.signature).as_str())?;
        let data = zvariant::serialized::Data::new(self.bytes.as_slice(), context());
        let (structure, _): (Structure, _) = data.deserialize_for_dynamic_signature(&signature)?;
        structure
            .into_fields()
            .into_iter()
            .map(|v| OwnedValue::try_from(v).map_err(zbus::Error::from))
            .collect()
    }

    /// Its fields as one structure, to send as a message's body; not for
    /// an empty body, which is `()`.
    ///
    /// # Errors
    /// If the body is empty, or its fields do not read.
    pub fn structure(&self) -> zbus::Result<Structure<'static>> {
        let mut structure = zvariant::StructureBuilder::new();
        for field in self.fields()? {
            structure = structure.append_field(Value::from(field));
        }
        Ok(structure.build()?)
    }
}

/// A portal reply's `(u response, a{sv} results)`.
#[must_use]
pub fn response(body: &Body) -> Option<(u32, HashMap<String, OwnedValue>)> {
    let fields = body.fields().ok()?;
    let [code, results] = <[OwnedValue; 2]>::try_from(fields).ok()?;
    let code = u32::try_from(&code).ok()?;
    let results: HashMap<String, OwnedValue> = HashMap::try_from(results).ok()?;
    Some((code, results))
}

/// The body of a portal reply.
///
/// # Errors
/// If the results cannot be written as D-Bus values.
pub fn response_body<S>(code: u32, results: HashMap<String, OwnedValue, S>) -> zbus::Result<Body> {
    let results: HashMap<String, Value> = results
        .into_iter()
        .map(|(k, v)| (k, Value::from(v)))
        .collect();
    Body::from_fields(vec![Value::from(code), Value::from(results)])
}

/// The files a portal reply hands the app: `uris` from the file chooser,
/// `uri` from a screenshot, `image` from the account, empty without a
/// picture.
#[must_use]
pub fn result_uris<S: BuildHasher>(results: &HashMap<String, OwnedValue, S>) -> Vec<String> {
    let owned = |key: &str| results.get(key).and_then(|v| v.try_clone().ok());
    let mut uris: Vec<String> = owned("uris")
        .and_then(|v| Vec::<String>::try_from(v).ok())
        .unwrap_or_default();
    let single = ["uri", "image"].into_iter().filter_map(owned);
    uris.extend(
        single
            .filter_map(|v| String::try_from(v).ok())
            .filter(|uri| !uri.is_empty()),
    );
    uris
}

#[cfg(test)]
mod tests;
