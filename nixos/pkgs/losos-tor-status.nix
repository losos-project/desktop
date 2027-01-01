# Says how far Tor has got with connecting (docs/schizo-mode.md, "The steps
# Settings shows"). Runs in the Tor gateway machine.
#
# Built from src/losos-tor-status. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-tor-status";
  version = "0.1.0";

  doCheck = true;

  meta = {
    description = "Say how far Tor has got with connecting, from its control socket";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-tor-status";
  };
}
