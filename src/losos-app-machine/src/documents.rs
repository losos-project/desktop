//! Files opened with an app: each becomes the app's through the document
//! portal, whose folder for the app is the one its machine sees.

use std::cell::RefCell;
use std::fmt::Write;
use std::path::Path;

use miette::Result;

use crate::names::AppId;
use crate::person::Person;
use crate::tool::{Tool, Tools};

/// How the files between two marks are named.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Marked {
    /// `@@`: by path.
    Paths,
    /// `@@u`: by path or address.
    Addresses,
}

/// Gives the files among some arguments to an app.
pub struct Documents<'a> {
    pub tools: &'a Tools,
    pub app: &'a AppId,
}

impl Documents<'_> {
    /// Has the portal running, so that the machine finds its folder. An app
    /// opens without it too, and then has no files of the person's.
    pub fn start(&self, person: &Person) {
        if person.runtime.join("doc/by-app").exists() {
            return;
        }
        if let Err(error) = self
            .tools
            .output(Tool::Flatpak, &["documents", self.app.as_str()])
        {
            tracing::warn!(%error, "the document portal does not run");
        }
    }

    /// The arguments with each marked file replaced by the app's own name
    /// for it, and the marks gone, as `flatpak run --file-forwarding` does.
    pub fn forward(&self, arguments: &[String]) -> Result<Vec<String>> {
        Self::replace(arguments, |path| self.export(path))
    }

    /// The files among some arguments, by their paths on the host.
    pub fn files(arguments: &[String]) -> Vec<String> {
        let files = RefCell::new(Vec::new());
        let _ = Self::replace(arguments, |path| {
            files.borrow_mut().push(path.to_owned());
            Ok(String::new())
        });
        files.into_inner()
    }

    fn replace(
        arguments: &[String],
        export: impl Fn(&str) -> Result<String>,
    ) -> Result<Vec<String>> {
        let mut marked = None;
        let mut forwarded = Vec::new();
        for argument in arguments {
            match (argument.as_str(), marked) {
                ("@@", None) => marked = Some(Marked::Paths),
                ("@@u", None) => marked = Some(Marked::Addresses),
                ("@@", Some(_)) => marked = None,
                (file, Some(kind)) => match Self::path(file, kind) {
                    Some(path) => {
                        let path = export(&path)?;
                        let address = kind == Marked::Addresses;
                        forwarded.push(if address { Self::address(&path) } else { path });
                    }
                    // A web address, say, is not a file to give.
                    None => forwarded.push(file.to_owned()),
                },
                (other, None) => forwarded.push(other.to_owned()),
            }
        }
        Ok(forwarded)
    }

    /// The path of `file` on the host, if it is one.
    fn path(file: &str, kind: Marked) -> Option<String> {
        match (file.strip_prefix("file://"), kind) {
            (Some(path), Marked::Addresses) => {
                let path = path.strip_prefix("localhost").unwrap_or(path);
                Self::decoded(path).filter(|path| path.starts_with('/'))
            }
            _ if kind == Marked::Addresses && file.contains("://") => None,
            _ => Some(file.to_owned()),
        }
    }

    fn export(&self, path: &str) -> Result<String> {
        if !Path::new(path).exists() {
            return Ok(path.to_owned());
        }
        let app = format!("--app={}", self.app);
        let arguments = ["document-export", "--allow-write", &app, "--", path];
        let exported = self.tools.output(Tool::Flatpak, &arguments)?;
        Ok(exported.trim_end_matches('\n').to_owned())
    }

    /// `%XX` undone; none if that is not text.
    fn decoded(text: &str) -> Option<String> {
        let mut bytes = Vec::with_capacity(text.len());
        let mut rest = text.as_bytes();
        while let Some((&byte, after)) = rest.split_first() {
            rest = after;
            if byte == b'%' {
                let (digits, after) = rest.split_at_checked(2)?;
                bytes.push(u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?);
                rest = after;
            } else {
                bytes.push(byte);
            }
        }
        String::from_utf8(bytes).ok()
    }

    fn address(path: &str) -> String {
        let mut address = String::from("file://");
        for &byte in path.as_bytes() {
            if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
                address.push(char::from(byte));
            } else {
                // Writing to a string cannot fail.
                let _ = write!(address, "%{byte:02X}");
            }
        }
        address
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forwarded(line: &[&str]) -> Vec<String> {
        let arguments: Vec<String> = line.iter().map(|&a| a.to_owned()).collect();
        Documents::replace(&arguments, |path| Ok(format!("/doc{path}"))).unwrap()
    }

    #[test]
    fn only_marked_files_are_given() {
        assert_eq!(
            forwarded(&["--new", "/a", "@@", "/b c", "@@", "/d"]),
            ["--new", "/a", "/doc/b c", "/d"]
        );
    }

    #[test]
    fn addresses_of_files_stay_addresses() {
        assert_eq!(
            forwarded(&["@@u", "file:///b%20c", "https://a.example/", "@@"]),
            ["file:///doc/b%20c", "https://a.example/"]
        );
        let marked = ["/a", "@@u", "file:///b%20c", "https://a.example/", "@@"];
        assert_eq!(Documents::files(&marked.map(str::to_owned)), ["/b c"]);
    }

    #[test]
    fn a_launcher_without_files_leaves_no_marks() {
        assert_eq!(forwarded(&["@@u", "@@"]), Vec::<String>::new());
    }
}
