//! Paths as `file://` URIs, and names from somewhere else made safe.

use std::fmt::Write as _;

/// The path a `file://` URI names, decoded; nothing for any other scheme,
/// another host, or a path that is not absolute or climbs with `..`.
#[must_use]
pub fn path_from_uri(uri: &str) -> Option<std::path::PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let rest = uri.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    if decoded.contains(&0) {
        return None;
    }
    let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(decoded));
    (!path
        .components()
        .any(|c| c == std::path::Component::ParentDir))
    .then_some(path)
}

/// A `file://` URI for `path`, escaping everything but RFC 3986's
/// unreserved characters and `/`.
#[must_use]
pub fn uri_from_path(path: &std::path::Path) -> String {
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(byte as char);
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

/// A file name from somewhere else, made safe to put in a folder: its last
/// part, without NULs or slashes, never empty, `.` or `..`.
#[must_use]
pub fn safe_name(name: &str) -> String {
    let last = name.rsplit('/').next().unwrap_or("");
    let cleaned: String = last.chars().filter(|c| *c != '\0').collect();
    match cleaned.as_str() {
        "" | "." | ".." => "file".to_owned(),
        _ => cleaned,
    }
}
