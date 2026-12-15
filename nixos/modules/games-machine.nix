# The games machine (docs/games-machine.md): where the Epic Games Launcher
# and Heroic Games Launcher run on a PC, so Fortnite Save the World and the
# other games installed from them have a machine of their own instead of
# the host. Its apps are on the host's desktop as that machine's, framed
# in its colour, in the palette whether it runs or not; picking one starts
# it.
#
# modules/machines.nix evaluates the guest (nixos/guest/games.nix) into a
# template, losos-games, and has the host make the machine `games` from it
# at the first boot, as flatpak-machine.nix does for Flatpak. Both
# launchers and the Windows games they run are x86-64 only, so an Arm
# image has neither the template nor the machine.
{
  lib,
  pkgs,
  ...
}:

lib.mkIf pkgs.stdenv.hostPlatform.isx86_64 {
  losos.machines.guests.losos-games = ../guest/games.nix;

  losos.machines.system.games = {
    template = "losos-games";
    label = "orange";
    # A game's files are large. Fortnite alone is over 100 GiB, and a
    # machine's disk only grows once, at its creation.
    disk = 256;
    memory = 8192;
  };
}
