//! Danube's command line.

use std::path::{Path, PathBuf};

use crate::{background, extension, Error};

pub(super) struct Args {
    pub(super) captive: bool,
    pub(super) watch: bool,
    pub(super) sandbox: bool,
    pub(super) uris: Vec<String>,
    /// `install-extension FILE`, `uninstall-extension ID` or
    /// `list-extensions`: done here, told to the running browser, no
    /// window.
    pub(super) extension: Option<extension::Command>,
    /// `--background URL` and its `--size` and `--scale`.
    background: Option<String>,
    size: Option<String>,
    scale: Option<String>,
}

pub(super) fn args() -> Args {
    let mut args = Args {
        captive: false,
        watch: false,
        sandbox: true,
        uris: Vec::new(),
        extension: None,
        background: None,
        size: None,
        scale: None,
    };
    let mut rest = std::env::args().skip(1);
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--captive-portal" => args.captive = true,
            "--no-sandbox" => args.sandbox = false,
            "--background" => args.background = rest.next(),
            "--size" => args.size = rest.next(),
            "--scale" => args.scale = rest.next(),
            "captive-watch" if args.uris.is_empty() => args.watch = true,
            "install-extension" | "uninstall-extension" | "list-extensions"
                if args.uris.is_empty() =>
            {
                args.extension = extension::Command::parse(&arg, &mut rest);
            }
            // A file given by path opens as a file:// URL.
            _ if Path::new(&arg).exists() && !arg.contains("://") => {
                let path = std::fs::canonicalize(&arg).unwrap_or_else(|_| PathBuf::from(&arg));
                args.uris.push(format!("file://{}", path.display()));
            }
            _ => args.uris.push(arg),
        }
    }
    args
}

/// The page `--background` asks for, checked; `None` without it.
pub(super) fn background_page(args: &Args) -> Result<Option<background::Page>, Error> {
    let Some(uri) = &args.background else {
        return Ok(None);
    };
    // A file given by path is shown as a file:// URL, as when opened.
    let uri = if Path::new(uri).is_absolute() {
        format!("file://{uri}")
    } else {
        uri.clone()
    };
    if !background::allowed(&uri) {
        return Err(Error::Background(format!(
            "{uri} is not an http(s) address or a file"
        )));
    }
    let (width, height) = args
        .size
        .as_deref()
        .and_then(background::parse_size)
        .ok_or_else(|| Error::Background("--size WIDTHxHEIGHT is missing".into()))?;
    let scale = match &args.scale {
        None => 1.0,
        Some(s) => s
            .parse()
            .ok()
            .filter(|s: &f64| (0.5..=8.0).contains(s))
            .ok_or_else(|| Error::Background(format!("--scale {s} is not 0.5 to 8")))?,
    };
    Ok(Some(background::Page {
        uri,
        width,
        height,
        scale,
    }))
}
