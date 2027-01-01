# Finds out whether a laptop's display has a notch, with one picture search
# (nixos/modules/notch.nix, docs/notch.md).
#
# Built from src/losos-notch. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-notch";
  version = "0.1.0";

  # Drawn laptops are measured; nothing is searched or downloaded.
  doCheck = true;

  meta = {
    description = "Find out whether a laptop's display has a notch";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-notch";
  };
}
