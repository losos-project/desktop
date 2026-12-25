//! Reading what the registry holds for a path: the layer of its manifest,
//! and its narinfo, rewritten.

use std::fmt::Write;

use crate::names::{is_digest, is_nar_file, is_store_hash};

/// Pick the layer titled `title` from a manifest's layers.
///
/// Input: the title on the first line, then one `<digest>\t<title>` per
/// layer. Output: the digest, or the empty string when no layer has that
/// title or its digest is not a sha256 one -- the only algorithm GHCR serves,
/// and a string that goes into a URL path next.
#[must_use]
pub fn pick(input: &str) -> String {
    let mut lines = input.lines();
    let Some(title) = lines.next() else {
        return String::new();
    };
    lines
        .filter_map(|line| line.split_once('\t'))
        .find(|(_, t)| *t == title)
        .map(|(digest, _)| digest)
        .filter(|digest| is_digest(digest))
        .map(String::from)
        .unwrap_or_default()
}

/// Point a narinfo's `URL:` back at this proxy.
///
/// Input: the store hash on the first line, then the narinfo as `nix copy`
/// wrote it. `URL: nar/<file>` becomes `URL: nar/<hash>/<file>`, which is the
/// one thing [`route`](crate::route()) needs to find the artifact again. Nothing else changes:
/// the signature covers the store path, the NAR's hash and size and the
/// references, not the URL, so a rewritten narinfo verifies exactly as the
/// original. Anything unexpected -- no URL, a URL elsewhere, two of them --
/// returns the empty string, and the proxy answers 502 rather than serve it.
#[must_use]
pub fn narinfo(input: &str) -> String {
    let Some((hash, text)) = input.split_once('\n') else {
        return String::new();
    };
    if !is_store_hash(hash) {
        return String::new();
    }
    let mut out = String::with_capacity(text.len() + 40);
    let mut urls = 0;
    for line in text.lines() {
        if let Some(url) = line.strip_prefix("URL: ") {
            urls += 1;
            match url.strip_prefix("nar/") {
                Some(file) if is_nar_file(file) => {
                    let _ = writeln!(out, "URL: nar/{hash}/{file}");
                }
                _ => return String::new(),
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if urls == 1 { out } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0c0x1c0lyb5dh3dkw4mv1bmp8vd6gn8f";
    const NAR: &str = "1w1fff338fvdw53sqgamddn1b2xgds473pv6y13gizdbqjv4i5p3.nar.xz";

    #[test]
    fn pick_finds_the_titled_sha256_layer() {
        let a = format!("sha256:{}", "a".repeat(64));
        let b = format!("sha256:{}", "b".repeat(64));
        let layers = format!("{NAR}\n{a}\t{HASH}.narinfo\n{b}\t{NAR}\n");
        assert_eq!(pick(&layers), b);
        assert_eq!(pick(&format!("other\n{a}\tx\n")), "");
        assert_eq!(pick("x\nsha512:abc\tx\n"), "");
        assert_eq!(pick(&format!("x\nsha256:{}/../\tx\n", "a".repeat(60))), "");
    }

    #[test]
    fn narinfo_url_points_back_here_and_nothing_else_moves() {
        let original = format!(
            "StorePath: /nix/store/{HASH}-hello-2.12\nURL: nar/{NAR}\nCompression: xz\n\
             NarHash: sha256:x\nNarSize: 1\nReferences: \nSig: k:abc\n"
        );
        let rewritten = narinfo(&format!("{HASH}\n{original}"));
        assert_eq!(
            rewritten,
            original.replace("URL: nar/", &format!("URL: nar/{HASH}/"))
        );
    }

    #[test]
    fn a_narinfo_pointing_elsewhere_is_refused() {
        for url in ["https://evil.example/x.nar", "nar/../x.nar", "nar/a/b.nar"] {
            assert_eq!(narinfo(&format!("{HASH}\nStorePath: x\nURL: {url}\n")), "");
        }
        assert_eq!(narinfo(&format!("{HASH}\nStorePath: x\n")), "");
        assert_eq!(
            narinfo(&format!("{HASH}\nURL: nar/{NAR}\nURL: nar/{NAR}\n")),
            ""
        );
        assert_eq!(narinfo(&format!("bad\nURL: nar/{NAR}\n")), "");
    }
}
