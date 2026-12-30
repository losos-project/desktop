//! A call's arguments, written again with the method's signature.

use serde::Serialize;
use serde::ser::{Error, SerializeTuple, Serializer};
use zbus::zvariant::{DynamicType, OwnedValue, Value};

/// For `GVariant`'s maybe. zvariant has that case only while a program of the
/// workspace asks for `GVariant`, so the matches below can't name it.
const NOT_DBUS: &str = "D-Bus has no such value";

/// A message's arguments with the signature a method has, not a struct's.
pub struct Args {
    pub signature: zbus::zvariant::Signature,
    pub fields: Vec<OwnedValue>,
}

impl DynamicType for Args {
    fn signature(&self) -> zbus::zvariant::Signature {
        self.signature.clone()
    }
}

impl serde::Serialize for Args {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        if let [field] = self.fields.as_slice() {
            return one(field, serializer);
        }
        let mut tuple = serializer.serialize_tuple(self.fields.len())?;
        for field in &self.fields {
            many(&mut tuple, field)?;
        }
        tuple.end()
    }
}

fn one<S: Serializer>(field: &OwnedValue, serializer: S) -> std::result::Result<S::Ok, S::Error> {
    if let Value::Fd(v) = &**field {
        return v.serialize(serializer);
    }
    if let Value::Value(v) = &**field {
        return v.serialize(serializer);
    }
    match &**field {
        Value::U8(v) => v.serialize(serializer),
        Value::Bool(v) => v.serialize(serializer),
        Value::I16(v) => v.serialize(serializer),
        Value::U16(v) => v.serialize(serializer),
        Value::I32(v) => v.serialize(serializer),
        Value::U32(v) => v.serialize(serializer),
        Value::I64(v) => v.serialize(serializer),
        Value::U64(v) => v.serialize(serializer),
        Value::F64(v) => v.serialize(serializer),
        Value::Str(v) => v.as_str().serialize(serializer),
        Value::Signature(v) => v.serialize(serializer),
        Value::ObjectPath(v) => v.serialize(serializer),
        Value::Array(v) => v.serialize(serializer),
        Value::Dict(v) => v.serialize(serializer),
        Value::Structure(v) => v.serialize(serializer),
        _ => Err(S::Error::custom(NOT_DBUS)),
    }
}

fn many<S: SerializeTuple>(tuple: &mut S, field: &OwnedValue) -> std::result::Result<(), S::Error> {
    if let Value::Fd(v) = &**field {
        return tuple.serialize_element(v);
    }
    if let Value::Value(v) = &**field {
        return tuple.serialize_element(&**v);
    }
    match &**field {
        Value::U8(v) => tuple.serialize_element(v),
        Value::Bool(v) => tuple.serialize_element(v),
        Value::I16(v) => tuple.serialize_element(v),
        Value::U16(v) => tuple.serialize_element(v),
        Value::I32(v) => tuple.serialize_element(v),
        Value::U32(v) => tuple.serialize_element(v),
        Value::I64(v) => tuple.serialize_element(v),
        Value::U64(v) => tuple.serialize_element(v),
        Value::F64(v) => tuple.serialize_element(v),
        Value::Str(v) => tuple.serialize_element(v.as_str()),
        Value::Signature(v) => tuple.serialize_element(v),
        Value::ObjectPath(v) => tuple.serialize_element(v),
        Value::Array(v) => tuple.serialize_element(v),
        Value::Dict(v) => tuple.serialize_element(v),
        Value::Structure(v) => tuple.serialize_element(v),
        _ => Err(S::Error::custom(NOT_DBUS)),
    }
}
