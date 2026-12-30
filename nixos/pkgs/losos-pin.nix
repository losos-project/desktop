# The LosOS commit the losos client and the box test are built from
# (losos.nix). The LosOS repository's desktop-pin workflow rewrites each
# value here in a pull request when it tags a release; the hashes are the
# client's sparse fetch, its vendored crates and the box's sparse fetch.
{
  rev = "328d24a80597a7ee3e1940143ea0a9fca3599e57";
  # The release, or the release this commit follows and the commit's date.
  version = "0.9.1";
  # What `losos --version` says: the tag, or the newest tag before it.
  release = "v0.9.1";
  hash = "sha256-Ab6ga85udi16suPxIZBrUHoxvzs1eviUO8E0c7e4CiM=";
  cargoHash = "sha256-GXbbLGcQce0AN8j620BhJhyktjvoyipn+dBovDh0PEM=";
  boxHash = "sha256-5mzBbdiqSDs9nJ1XVZ+ZhJBxM/1eBMIBKSfQJSapr0I=";
}
