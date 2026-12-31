# A machine's kernel modules (../common.nix): what a machine made from a
# template can have, which is virtio's devices and what the kernel makes up
# itself. The drivers for a PC's hardware would be a tenth of the template.
{
  config,
  lib,
  pkgs,
  ...
}:

{
  system.modulesTree = lib.mkForce [
    (pkgs.callPackage ../../pkgs/machine-modules.nix { inherit (config.boot.kernelPackages) kernel; })
  ];
  # The initrd's own list is for a PC as well: SATA, NVMe, USB keyboards.
  # What finds a machine's disk is in the qemu-guest profile.
  boot.initrd.includeDefaultModules = false;
}
