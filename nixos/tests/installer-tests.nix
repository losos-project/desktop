# The installer ISO's VM tests, for flake.nix's checks: UEFI, legacy BIOS
# through Limine's El Torito image, and UEFI with Secure Boot on under
# Microsoft's keys, and the Try entry attaching the disk.
{ self, pkgs }:

let
  run = file: args: pkgs.testers.runNixOSTest (import file ({ inherit self; } // args));
in
{
  installer-boot = run ./installer-boot.nix { };
  installer-boot-bios = run ./installer-boot.nix { bios = true; };
  installer-secure-boot = run ./installer-secure-boot.nix { };
  # The Try entry's initrd attaching the ISO's disk, with the medium plugged in
  # late (try.nix).
  try-attach = import ./try-attach.nix { inherit self pkgs; };
}
