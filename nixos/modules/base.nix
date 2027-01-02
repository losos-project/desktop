# The part of LosOS Desktop that does not depend on how it boots: the desktop,
# its accounts, network and services, pm, and the rule that the system is an
# image nothing rebuilds in place.
#
# default.nix adds UEFI, the verity /usr, sysupdate and the installer.
{
  config,
  lib,
  pkgs,
  ...
}:
{
  imports = [
    ./options.nix
    ./branding.nix
    ./accounts.nix
    ./home-folders.nix
    ./sign-in.nix
    ./setup.nix
    ./network.nix
    ./desktop.nix
    ./kms.nix
    ./assistant.nix
    ./enhanced-assistance.nix
    ./danube.nix
    ./adblock.nix
    # flatpak.nix is not here: its apps take KVM, which only a PC's image
    # brings with the rest of its machines (flatpak-apps.nix).
    ./services.nix
    ./kernel-hardening.nix
    ./ping.nix
    ./focus.nix
    ./fullscreen.nix
    ./notch.nix
    ./phones.nix
    ./connect.nix
    ./power.nix
    ./report.nix
    ./backup.nix
    ./docs.nix
    ./losos-boxes.nix
    ./company.nix
    ./app-windows.nix
    ./userland.nix
  ];

  nixpkgs.overlays = [ (import ../pkgs) ];

  # linuxPackages_latest, not the channel's default: the kernel is this
  # project's own build (kernel-hardening.nix) and is rebuilt by CI anyway, so
  # it never substitutes from cache.nixos.org, and tracking the newest series
  # is what nixos-unstable is here for (flake.nix). The channel's default
  # kernel can sit a whole series behind linuxPackages_latest for weeks.
  boot.kernelPackages = lib.mkDefault pkgs.linuxPackages_latest;

  # Its name is losos.branding.name (branding.nix).
  system.nixos.distroId = "losos-desktop";

  # The image cannot be rebuilt in place and carries no Nix: an update is a
  # new image, not a switch. LosOS's layout turns both on (rebuild.nix).
  nix.enable = lib.mkDefault false;
  system.switch.enable = lib.mkDefault false;

  # /etc is an overlay of the generated tree rather than files written by an
  # activation script, which is what lets it be assembled without perl and
  # makes it read the same on every boot. Mutable, because NetworkManager,
  # homed and hostnamed all keep state under /etc and the root partition is
  # where state lives here.
  system.etc.overlay = {
    enable = true;
    mutable = true;
  };

  # System users come from systemd-sysusers, reading sysusers.d generated from
  # users.users -- the upstream tool, not NixOS's perl script and not userborn.
  # Human users are not here at all: see accounts.nix.
  systemd.sysusers.enable = true;
  users.mutableUsers = false;

  # The image does not include Nix or nixos-rebuild, so the manual is not useful
  # on the installed system. Its own handbook is (handbook.nix).
  documentation.nixos.enable = false;

  # The NixOS release the option defaults above were written against.
  system.stateVersion = "26.05";
}
