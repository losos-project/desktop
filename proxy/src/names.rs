//! What is a valid name: hashes, files, channels and digests.

/// Nix's base-32 alphabet: the digits and lowercase letters without e, o, t, u.
const NIX32: &str = "0123456789abcdfghijklmnpqrsvwxyz";

/// The architecture a release is built for.
pub(crate) const ARCH: &str = "x86_64";

/// One part of a split cache, as CI's `split -d -a 2` names it.
pub(crate) fn is_cache_part(s: &str) -> bool {
    s.strip_prefix("ccache.tar.zst.part-")
        .is_some_and(|n| n.len() == 2 && n.chars().all(|c| c.is_ascii_digit()))
}

/// A content digest: the only algorithm GHCR serves, and a string that goes
/// into a URL path next.
pub(crate) fn is_digest(s: &str) -> bool {
    s.strip_prefix("sha256:")
        .is_some_and(|hex| hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

fn is_nix32(s: &str, len: std::ops::RangeInclusive<usize>) -> bool {
    len.contains(&s.len()) && s.chars().all(|c| NIX32.contains(c))
}

/// A store path's hash part: exactly 32 characters of base 32.
pub(crate) fn is_store_hash(s: &str) -> bool {
    is_nix32(s, 32..=32)
}

/// A NAR's file name as `nix copy` writes it: its file hash in base 32 and a
/// compression suffix.
pub(crate) fn is_nar_file(s: &str) -> bool {
    let Some((hash, suffix)) = s.split_once('.') else {
        return false;
    };
    is_nix32(hash, 1..=64) && ["nar", "nar.xz", "nar.zst", "nar.bz2"].contains(&suffix)
}

/// A release channel, such as `nightly` (`losos.channel`), and short
/// enough that `<channel>-<arch>` stays a valid OCI tag.
pub(crate) fn is_channel(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
}

/// A release file name. No slash, no leading dot, nothing a shell or a URL
/// would read twice.
pub(crate) fn is_release_file(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && !s.starts_with('.')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}
