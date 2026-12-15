# Chooses a machine's drivers at boot from its nixos-facter report
# (nixos/modules/hardware.nix, docs/drivers.md).
#
# Built from src/losos-hardware. The workspace's Cargo.lock pins every crate
# (workspace.nix).
{
  lib,
  losos-workspace,
}:

losos-workspace.member {
  pname = "losos-hardware";
  version = "0.1.0";

  # Plans for a hybrid laptop, an unsupported NVIDIA card and a VM, from
  # reports in facter's shape; no hardware or root needed.
  doCheck = true;

  meta = {
    description = "Choose a machine's drivers at boot from its nixos-facter report";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-hardware";
  };
}
