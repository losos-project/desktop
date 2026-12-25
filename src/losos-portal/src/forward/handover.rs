//! The files that a request or its answer names, handed over between the
//! host and a machine.

use std::collections::HashMap;

use zvariant::{OwnedValue, Value};

use super::request::fail;
use super::{Place, Relay};
use crate::files::Staging;
use crate::picture::Picture;
use crate::{
    path_from_uri, response, response_body, result_uris, uri_from_path, Body, Reply, FILE_CHOOSER,
    SCREENSHOT, WALLPAPER,
};

/// What leaves a machine with a request: nothing that names a path here,
/// which the portal machine cannot see, and a wallpaper's picture itself.
pub(super) fn outgoing(
    interface: &str,
    method: &str,
    fields: &mut [Value<'static>],
    place: Place,
) -> std::result::Result<(), Box<Reply>> {
    if place == Place::Machine && interface == WALLPAPER && method == "SetWallpaperURI" {
        // (handle, app_id, parent_window, uri, options)
        if let Some(Value::Str(uri)) = fields.get(3) {
            let local = path_from_uri(uri).ok_or_else(|| fail("not a local file"))?;
            let uploaded = Picture::open(&local)
                .and_then(|picture| picture.upload(place))
                .map_err(fail)?;
            fields[3] = Value::from(uri_from_path(&uploaded));
        }
        return Ok(());
    }
    if place == Place::Machine && interface == FILE_CHOOSER {
        // (handle, app_id, parent_window, title, options)
        if let Some(Value::Dict(options)) = fields.get(4) {
            let options: HashMap<String, OwnedValue> =
                HashMap::try_from(Value::Dict(options.try_clone().map_err(fail)?)).map_err(fail)?;
            let kept: HashMap<String, Value> = options
                .into_iter()
                .filter(|(key, _)| !matches!(key.as_str(), "current_folder" | "current_file"))
                .map(|(k, v)| (k, Value::from(v)))
                .collect();
            fields[4] = Value::from(kept);
        }
    }
    Ok(())
}

/// What reaches the app in a machine: its copies of the files the person
/// picked for it, in place of the host's.
pub(super) fn incoming(
    interface: &str,
    method: &str,
    body: Body,
    staging: &Staging,
    place: Place,
) -> std::result::Result<Body, Box<Reply>> {
    if interface != FILE_CHOOSER && interface != SCREENSHOT {
        return Ok(body);
    }
    let Some((0, mut results)) = response(&body) else {
        return Ok(body);
    };
    // A file about to be saved has nothing to fetch yet.
    let fetch = !(interface == FILE_CHOOSER && method != "OpenFile");
    let mut local = Vec::new();
    for uri in result_uris(&results) {
        let host = path_from_uri(&uri).ok_or_else(|| fail("not a local file"))?;
        let copy = staging
            .place(&host, fetch, || Relay::connect(place))
            .map_err(|e| fail(format!("cannot copy {} here: {e}", host.display())))?;
        local.push(uri_from_path(&copy));
    }
    if results.contains_key("uris") {
        let uris = OwnedValue::try_from(Value::from(local.clone())).map_err(fail)?;
        results.insert("uris".to_owned(), uris);
    } else if let Some(uri) = local.first() {
        results.insert(
            "uri".to_owned(),
            OwnedValue::from(zvariant::Str::from(uri.clone())),
        );
    }
    response_body(0, results).map_err(fail)
}
