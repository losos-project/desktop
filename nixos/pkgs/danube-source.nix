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
    # The window is gpui, which Cargo.lock takes from a pinned revision of
    # its git repository, and gpui takes two crates from Zed's.
    # allowBuiltinFetchGit fetches the other git pins with Nix's own
    # fetcher; these two get a hash, so that fetchgit takes the one commit
    # with depth 1 rather than every branch, tag and pull request: Zed is
    # over a gigabyte. One crate's name stands for the repository, and a
    # new revision in Cargo.lock moves the hash (the build prints the one
    # it got).
    allowBuiltinFetchGit = true;
    outputHashes = {
      "gpui-0.3.0" = "sha256-5zRpa7MdeFxwDaGclUTapL7G//3rwyglmeD4cBE36yo=";
      "syntax_theme-0.1.0" = "sha256-7LY1sjsd0YqokV/kcVJSh8OKAw1V596OCsrLgwAgJVw=";
    };
  };
}
