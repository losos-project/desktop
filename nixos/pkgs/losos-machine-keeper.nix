# Keeps the machines on this computer and starts QEMU for them
# (nixos/modules/machine-keeper.nix, docs/hypervisor.md, "Who keeps the
# machines").
#
# Built from src/losos-machine-keeper. The workspace's Cargo.lock pins every
# crate (workspace.nix).
{
  lib,
  losos-workspace,
  qemu-utils,
}:

losos-workspace.member {
  pname = "losos-machine-keeper";
  version = "0.1.0";

  # Definitions as libvirt left them, and what QEMU is told of them: no
  # machine, bus or root needed. qemu-img makes an image to read.
  doCheck = true;
  nativeCheckInputs = [ qemu-utils ];

  meta = {
    description = "Keep the machines of a desktop and start QEMU for them";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-machine-keeper";
  };
}
