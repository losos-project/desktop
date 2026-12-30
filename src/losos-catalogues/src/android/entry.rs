//! `entry.jar`: checked the way Android checks a signed JAR, with OpenSSL
//! for the signature itself. The certificate is compared with the one the
//! repository is known by, not with a certificate authority.

use serde::Deserialize;

use crate::{digest::Digest, error::Error, scratch::Scratch, tool::Tool};

#[derive(Deserialize)]
pub struct Entry {
    index: IndexFile,
}

#[derive(Deserialize)]
struct IndexFile {
    name: String,
    sha256: String,
}

impl Entry {
    /// What the JAR says, once every step from the certificate to
    /// `entry.json` has been checked.
    pub fn verified(jar: &[u8], fingerprint: &str, title: &'static str) -> Result<Self, Error> {
        let wrong = || Error::Signature(title);
        let scratch = Scratch::new(&format!("entry-{}", &fingerprint[..8]))?;
        let jar = scratch.write("entry.jar", jar)?;
        let file = |name: &str| Tool::named("unzip").output(&["-p", &jar, name]);
        // The signer's own name is in the file's: CIARANG.RSA, NEBO.RSA.
        let block = scratch.write("block", &file("META-INF/*.RSA")?)?;
        let digests = file("META-INF/*.SF")?;
        let content = scratch.write("signed", &digests)?;
        let signer = scratch.path("signer.pem");
        let checked = Tool::named("openssl").run(&[
            "cms",
            "-verify",
            "-binary",
            "-inform",
            "DER",
            "-in",
            &block,
            "-content",
            &content,
            "-noverify",
            "-signer",
            &signer,
            "-out",
            "/dev/null",
        ])?;
        if !checked.ok() {
            return Err(wrong());
        }
        let certificate =
            Tool::named("openssl").output(&["x509", "-in", &signer, "-outform", "DER"])?;
        if Digest::of(&certificate).to_string() != fingerprint {
            return Err(wrong());
        }
        let manifest = file("META-INF/MANIFEST.MF")?;
        let entry = file("entry.json")?;
        let whole = Attributes::of(&digests);
        let named = Attributes::of(&manifest);
        if whole.main("SHA-256-Digest-Manifest") != Some(Digest::of(&manifest))
            || named.section("entry.json", "SHA-256-Digest") != Some(Digest::of(&entry))
        {
            return Err(wrong());
        }
        serde_json::from_slice(&entry).map_err(|e| Error::Unexpected(title, e.to_string()))
    }

    /// Where the index is, below the repository's address.
    pub fn index_path(&self) -> &str {
        &self.index.name
    }

    pub fn index_digest(&self, title: &'static str) -> Result<Digest, Error> {
        // It is joined to the repository's address.
        if !self.index.name.starts_with('/') || self.index.name.contains("..") {
            return Err(Error::Unexpected(title, self.index.name.clone()));
        }
        Digest::hex(&self.index.sha256)
            .ok_or_else(|| Error::Unexpected(title, "no digest for its index".into()))
    }
}

/// The `Name: value` lines of a JAR's manifest, a section between empty
/// lines at a time.
struct Attributes(Vec<Vec<(String, String)>>);

impl Attributes {
    fn of(bytes: &[u8]) -> Self {
        let text = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
        // A long value goes on in the next line, after one space.
        let text = text.replace("\n ", "");
        let sections = text.split("\n\n").map(|section| {
            section
                .lines()
                .filter_map(|line| line.split_once(": "))
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect()
        });
        Self(sections.collect())
    }

    fn main(&self, name: &str) -> Option<Digest> {
        Self::digest(self.0.first()?, name)
    }

    fn section(&self, file: &str, name: &str) -> Option<Digest> {
        let named = |line: &(String, String)| line.0 == "Name" && line.1 == file;
        Self::digest(self.0.iter().find(|lines| lines.iter().any(named))?, name)
    }

    fn digest(lines: &[(String, String)], name: &str) -> Option<Digest> {
        let (_, value) = lines.iter().find(|(key, _)| key == name)?;
        Digest::base64(value)
    }
}
