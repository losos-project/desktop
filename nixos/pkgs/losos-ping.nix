# Counts a LosOS Desktop whose person turned that on (nixos/modules/ping.nix,
# docs/pings.md).
#
# Built from src/losos-ping. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{ lib, losos-workspace }:

losos-workspace.member {
  pname = "losos-ping";
  version = "0.1.0";

  # Tokens from a service of the tests' own; no network needed.
  doCheck = true;

  meta = {
    description = "Count this computer, if its person asked for that";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-ping";
  };
}
