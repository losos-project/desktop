# What Danube is built from: its crates of the root Cargo workspace and
# the crates they need, as a workspace of their own (workspace-part.nix), so
# that nothing of the other programs' rides along. Read by the Danube machine
# (../modules/danube-machine-cd.nix) and by danube.nix.
{ lib, runCommand }:
let
  part = import ./workspace-part.nix { inherit lib runCommand; } (
    path: lib.hasPrefix "src/danube/" path || path == "src/losos-words"
  );
in
{
  inherit (part) src;
  # rustPlatform's `cargoLock`, or importCargoLock's argument.
  cargoLock = {
    lockFile = part.cargoLock;
    # The window is gpui, which Cargo.lock takes from a pinned git revision
    # of Zed rather than from crates.io. allowBuiltinFetchGit fetches the
    # other git pins with Nix's own fetcher; Zed gets a hash, so that
    # fetchgit takes the one commit with depth 1 rather than every branch,
    # tag and pull request of a repository that is most of a gigabyte.
    # One crate's name stands for the repository, and a new Zed revision
    # in Cargo.lock moves the hash (the build prints the one it got).
    allowBuiltinFetchGit = true;
    outputHashes."gpui-0.2.2" = "sha256-qllXMPGCBVKY14MwcClqGEVAB36nJY+3/CF2MBe2IRw=";
  };
}
