# Asks a running machine of the OS's own to shut down, and plugs network cards
# into it and out of it, over its QEMU's monitor
# (nixos/modules/service-machine-unit.nix).
#
# Built from src/losos-vm. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-vm";
  version = "0.1.0";

  # Against a stand-in for the monitor.
  doCheck = true;

  meta = {
    description = "Shut down LosOS's own machines and plug network cards into them";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-vm";
  };
}
