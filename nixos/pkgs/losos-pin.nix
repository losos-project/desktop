# The LosOS commit the losos client and the box test are built from
# (losos.nix). The LosOS repository's desktop-pin workflow rewrites each
# value here in a pull request when it tags a release; the hashes are the
# client's sparse fetch, its vendored crates and the box's sparse fetch.
{
  rev = "9ee14c06fa1e9492ed60703add198b2a817e5e53";
  # The release, or the release this commit follows and the commit's date.
  version = "0.7.0-unstable-2026-12-12";
  # What `losos --version` says: the tag, or the newest tag before it.
  release = "v0.7.0";
  hash = "sha256-CSXPqqQdM3Hm7qv9ptdCnTNwkY8SdPwBBwHZYYB7qog=";
  cargoHash = "sha256-cX8FvHrCtUMConmtJ0NPPzdNKBSgC9TPQ+kk01B6ht0=";
  boxHash = "sha256-kk5WBqUrUqov0GZCg4BGOFhChvHZUCbN/Yxbac67UP4=";
}
