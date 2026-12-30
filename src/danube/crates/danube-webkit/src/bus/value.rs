//! D-Bus values: what a call sends, and what a reply or a signal brings.

use std::ffi::{c_char, CStr, CString};
use std::ptr;

use crate::{
    cstring,
    cstrings::signed_len,
    ffi::{
        g_variant_get_child_value, g_variant_get_string, g_variant_get_type_string,
        g_variant_get_uint32, g_variant_get_variant, g_variant_n_children, g_variant_new_array,
        g_variant_new_boolean, g_variant_new_dict_entry, g_variant_new_int32, g_variant_new_string,
        g_variant_new_strv, g_variant_new_tuple, g_variant_new_uint32, g_variant_new_variant,
        g_variant_type_string_is_valid, g_variant_unref, gsize, GVariant,
    },
    gbool, string, FALSE,
};

/// A D-Bus value to send, as `GVariant` takes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Var {
    Str(String),
    U32(u32),
    I32(i32),
    Bool(bool),
    /// `as`
    Strings(Vec<String>),
    /// `a{sv}`
    Dict(Vec<(String, Var)>),
    /// An array of the given element type (`(us)`), which an empty one
    /// still needs.
    Array(&'static str, Vec<Var>),
    /// The call's arguments, or a struct inside them.
    Tuple(Vec<Var>),
}

impl Var {
    /// A floating `GVariant`, which whatever takes it consumes. It panics
    /// for a [`Var::Array`] whose type is not one, or not its items'.
    pub(super) unsafe fn to_gvariant(&self) -> *mut GVariant {
        unsafe {
            match self {
                Var::Str(s) => g_variant_new_string(cstring(s).as_ptr()),
                Var::U32(n) => g_variant_new_uint32(*n),
                Var::I32(n) => g_variant_new_int32(*n),
                Var::Bool(b) => g_variant_new_boolean(gbool(*b)),
                Var::Strings(list) => {
                    let owned: Vec<CString> = list.iter().map(|s| cstring(s)).collect();
                    let pointers: Vec<*const c_char> = owned.iter().map(|s| s.as_ptr()).collect();
                    // Copies the strings.
                    g_variant_new_strv(pointers.as_ptr(), signed_len(pointers.len()))
                }
                Var::Dict(entries) => {
                    let children: Vec<*mut GVariant> = entries
                        .iter()
                        .map(|(key, value)| {
                            g_variant_new_dict_entry(
                                g_variant_new_string(cstring(key).as_ptr()),
                                g_variant_new_variant(value.to_gvariant()),
                            )
                        })
                        .collect();
                    // G_VARIANT_TYPE("{sv}") is a cast of the type string.
                    g_variant_new_array(
                        c"{sv}".as_ptr().cast(),
                        children.as_ptr(),
                        children.len() as gsize,
                    )
                }
                Var::Array(element, items) => {
                    let element = cstring(element);
                    assert!(
                        g_variant_type_string_is_valid(element.as_ptr()) != FALSE,
                        "{element:?} is not a D-Bus type"
                    );
                    let children: Vec<*mut GVariant> =
                        items.iter().map(|v| v.to_gvariant()).collect();
                    let array = g_variant_new_array(
                        element.as_ptr().cast(),
                        children.as_ptr(),
                        children.len() as gsize,
                    );
                    assert!(
                        !array.is_null(),
                        "an item of an array of {element:?} is not one"
                    );
                    array
                }
                Var::Tuple(items) => {
                    let children: Vec<*mut GVariant> =
                        items.iter().map(|v| v.to_gvariant()).collect();
                    g_variant_new_tuple(children.as_ptr(), children.len() as gsize)
                }
            }
        }
    }
}

/// A D-Bus value received: the kinds the notification signals and the
/// portals' replies carry, and anything else.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    U32(u32),
    Str(String),
    /// `as`
    Strings(Vec<String>),
    /// `a{sv}`, each value unwrapped from its variant.
    Dict(Vec<(String, Arg)>),
    Other,
}

impl Arg {
    /// The value under `key` in a [`Arg::Dict`].
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Arg> {
        match self {
            Arg::Dict(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

/// One `GVariant` as an [`Arg`]; `value` stays the caller's.
unsafe fn arg(value: *mut GVariant) -> Arg {
    unsafe {
        let kind = CStr::from_ptr(g_variant_get_type_string(value)).to_bytes();
        let child = |n| g_variant_get_child_value(value, n);
        match kind {
            b"u" => Arg::U32(g_variant_get_uint32(value)),
            b"s" | b"o" => {
                Arg::Str(string(g_variant_get_string(value, ptr::null_mut())).unwrap_or_default())
            }
            b"v" => {
                let inner = g_variant_get_variant(value);
                let parsed = arg(inner);
                g_variant_unref(inner);
                parsed
            }
            b"as" => Arg::Strings(
                (0..g_variant_n_children(value))
                    .map(|n| {
                        let s = child(n);
                        let text =
                            string(g_variant_get_string(s, ptr::null_mut())).unwrap_or_default();
                        g_variant_unref(s);
                        text
                    })
                    .collect(),
            ),
            b"a{sv}" => Arg::Dict(
                (0..g_variant_n_children(value))
                    .map(|n| {
                        let entry = child(n);
                        let (key, value) = (
                            g_variant_get_child_value(entry, 0),
                            g_variant_get_child_value(entry, 1),
                        );
                        let pair = (
                            string(g_variant_get_string(key, ptr::null_mut())).unwrap_or_default(),
                            arg(value),
                        );
                        g_variant_unref(key);
                        g_variant_unref(value);
                        g_variant_unref(entry);
                        pair
                    })
                    .collect(),
            ),
            _ => Arg::Other,
        }
    }
}

/// The children of a tuple `GVariant` (a reply's or a signal's arguments).
pub(super) unsafe fn args(tuple: *mut GVariant) -> Vec<Arg> {
    if tuple.is_null() {
        return Vec::new();
    }
    let count = unsafe { g_variant_n_children(tuple) };
    (0..count)
        .map(|n| unsafe {
            let child = g_variant_get_child_value(tuple, n);
            let parsed = arg(child);
            g_variant_unref(child);
            parsed
        })
        .collect()
}

#[cfg(test)]
mod tests;
