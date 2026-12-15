# Finds the LosOS boxes on the local network through systemd-resolved and
# offers each one as an application (nixos/modules/losos-boxes.nix,
# docs/losos-boxes.md).
#
# Built from src/losos-boxes. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-boxes";
  version = "0.1.0";

  # resolved's replies, the boxes' bookkeeping and the entries they get;
  # no network or resolved needed. nixos/tests/losos-boxes.nix finds real
  # boxes.
  doCheck = true;

  meta = {
    description = "Offer the LosOS boxes on the local network as applications";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-boxes";
  };
}
