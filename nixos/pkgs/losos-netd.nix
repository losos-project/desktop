# The network machine's one program (docs/network-machine.md): its PID 1,
# the daemon that runs the cards, Wi-Fi, DHCP, the routing and schizo
# mode, and the nmcli the host's Settings talk to.
#
# Built from src/losos-netd. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-netd";
  version = "0.1.0";

  # nmcli's language, the saved networks and wpa_supplicant's answers.
  doCheck = true;

  meta = {
    description = "The network machine's init, network daemon and nmcli";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-netd";
  };
}
