# Avahi's D-Bus service with systemd-resolved behind it, for the print dialogs
# (nixos/modules/avahi.nix, docs/peripherals.md).
#
# Built from src/losos-avahi. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-avahi";
  version = "0.1.0";

  # The questions and the records; the printers test has the bus and a network.
  doCheck = true;

  meta = {
    description = "Answer what programs ask Avahi with systemd-resolved";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-avahi";
  };
}
