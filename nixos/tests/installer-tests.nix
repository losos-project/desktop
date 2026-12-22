# The installer ISO's VM tests, for flake.nix's checks: UEFI, legacy BIOS
# through Limine's El Torito image, and UEFI with Secure Boot on under
# Microsoft's keys. And its live update, which needs no VM.
{ self, pkgs }:

let
  run = file: args: pkgs.testers.runNixOSTest (import file ({ inherit self; } // args));
in
{
  installer-boot = run ./installer-boot.nix { };
  installer-boot-bios = run ./installer-boot.nix { bios = true; };
  installer-secure-boot = run ./installer-secure-boot.nix { };
  installer-live = import ./installer-live.nix { inherit pkgs; };
}
