//! A signed JAR, as a repository's `entry.jar` is and Android's oldest way to
//! sign an app: a block signs `META-INF/*.SF`, which has the manifest's digest.

use crate::{digest::Digest, error::Error, scratch::Scratch, tool::Tool};

pub struct Jar<'a> {
    path: &'a str,
    /// Where OpenSSL's files go.
    scratch: &'a Scratch,
}

impl<'a> Jar<'a> {
    pub fn new(path: &'a str, scratch: &'a Scratch) -> Self {
        Self { path, scratch }
    }

    /// A file in it.
    pub fn file(&self, name: &str) -> Result<Vec<u8>, Error> {
        Tool::named("unzip").output(&["-p", self.path, name])
    }

    /// `META-INF/*.SF` and the digest of the certificate that signs it, if
    /// the signature is right. Two signers' files come as one, and then it
    /// is not.
    pub fn signed(&self) -> Result<Option<(Vec<u8>, Digest)>, Error> {
        // The signer's own name is in the file's: CIARANG.RSA, NEBO.EC.
        let block = self.file("META-INF/*.[RDE][SC]*")?;
        let block = self.scratch.write("block", &block)?;
        let digests = self.file("META-INF/*.SF")?;
        let content = self.scratch.write("signed", &digests)?;
        let signer = self.scratch.path("signer.pem");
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
            return Ok(None);
        }
        let certificate =
            Tool::named("openssl").output(&["x509", "-in", &signer, "-outform", "DER"])?;
        Ok(Some((digests, Digest::of(&certificate))))
    }
}
