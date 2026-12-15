# Carries the schizo gateway's connections out through the person's LosOS
# edge, over Tor: Tor to the edge's onion service, then the edge's SOCKS5
# exit to the address each connection was meant for (docs/schizo-mode.md,
# "Through an edge"). Runs in the Tor gateway machine.
#
# Built from src/losos-edge-chain. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-edge-chain";
  version = "0.1.0";

  # The edge file and both handshakes against a stand-in for Tor and the
  # edge; the redirect itself needs the gateway's firewall.
  doCheck = true;

  meta = {
    description = "Carry a Tor gateway's connections out through a LosOS edge's onion exit";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-edge-chain";
  };
}
