# Moves USB devices into the machines that drive them, on the host and in
# those machines (nixos/modules/peripherals.nix, docs/peripherals.md).
#
# Built from src/losos-peripherals. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-peripherals";
  version = "0.1.0";

  # Routes, descriptors, input capabilities and the virtual controller's
  # ports, from what sysfs would say; no devices or root needed. The ioctls
  # it makes are tested with it.
  doCheck = true;
  cargoTestExtraArgs = "-p losos-device-calls";

  meta = {
    description = "Move USB devices into the machines that drive them";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-peripherals";
  };
}
