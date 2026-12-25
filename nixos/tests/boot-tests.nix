# The VM tests that start the image itself from its own disk, for flake.nix's
# checks.
{ self, pkgs }:

let
  run = file: args: pkgs.testers.runNixOSTest (import file ({ inherit self; } // args));
in
{
  # The two CI publishes no release without: the login screen comes up, under
  # UEFI and on a legacy BIOS.
  start = run ./start.nix { };
  start-bios = run ./start.nix { bios = true; };
  # The systemd pieces are actually in place.
  boot = run ./boot.nix { };
  # The same image on a legacy BIOS, started by Limine (bios.nix).
  boot-bios = run ./boot-bios.nix { };
  # The same image with Secure Boot on: shim, the signed Limine and UKI, and
  # the Security page's check passing (secure-boot.nix).
  secure-boot = run ./secure-boot.nix { };
  # /home over two disks through a factory reset (home-disks.nix).
  home-disks = run ./home-disks.nix { };
  # And with one of the two missing, on a small machine of its own.
  home-disks-missing = pkgs.testers.runNixOSTest ./home-disks-missing.nix;
}
